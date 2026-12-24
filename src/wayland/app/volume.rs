//! The volume of the bars: one connection for all of them, its glyph and tooltip, and what the
//! mouse does.

use std::task::{Context, Poll};

use wayland_client::QueueHandle;
use zruntime::{Runtime, Shared};

use super::{App, BTN_LEFT, BTN_MIDDLE};
use crate::config::{self, Config, Item};
use crate::layout::{Mark, VolumeFace};
use crate::symbols::Symbol;
use crate::volume::Sink;
use crate::volume::client::{Client, Timing, server_address};

pub(super) struct VolumeState {
    /// Nothing more to start: it runs, or is not wanted.
    started: bool,
    client: Client,
    shown: Option<(VolumeFace, Symbol)>,
}

impl VolumeState {
    pub(super) fn new(config: &Config) -> Self {
        Self {
            client: Client::off(),
            started: !config.shows(Item::Volume),
            shown: None,
        }
    }

    /// Only once there is a bar to show it on, as the tray.
    fn start(&mut self, runtime: &Runtime<Shared>) {
        if !std::mem::replace(&mut self.started, true) {
            let address = server_address(|name| std::env::var(name).ok());
            self.client = Client::new(runtime, address, Timing::default());
        }
    }

    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        self.client.poll(cx)
    }

    /// The face with the configured glyph, and the symbol that says the same.
    pub(super) fn shown(&self) -> Option<(VolumeFace, Symbol)> {
        self.shown.clone()
    }

    pub(super) fn tooltip(&self) -> Option<String> {
        Some(self.client.sink()?.tooltip())
    }
}

/// What is drawn for `sink` where no font has its glyph.
fn symbol(config: &config::Volume, sink: &Sink) -> Symbol {
    if sink.muted {
        Symbol::Muted
    } else if sink.bluetooth && !config.bluetooth_icon.is_empty() {
        Symbol::Headphones
    } else {
        // At most 2, so it fits.
        Symbol::Speaker((sink.percent() * 3 / 100).min(2) as u8 + 1)
    }
}

/// What is drawn for `sink`.
fn face(config: &config::Volume, sink: &Sink) -> VolumeFace {
    let percent = sink.percent();
    let glyph = if sink.muted {
        &config.muted_icon
    } else if sink.bluetooth && !config.bluetooth_icon.is_empty() {
        &config.bluetooth_icon
    } else {
        let count = config.icons.len();
        let step = (percent as usize * count / 100).min(count.saturating_sub(1));
        config.icons.get(step).map_or("", String::as_str)
    };
    VolumeFace {
        mark: Mark::Glyph(glyph.to_owned()),
        color: if sink.muted {
            config.muted_color
        } else {
            config.color
        },
        percentage: config.percentage.then(|| format!("{percent}%")),
    }
}

impl App {
    /// Takes over what the sound server says.
    pub(super) fn update_volume(&mut self) {
        if self.ready && !self.outputs.is_empty() {
            self.volume.start(&self.runtime);
        }
        if self.volume.client.take_changed() {
            self.show_volume();
        }
    }

    /// What is shown of the sink, as the configuration has it.
    pub(super) fn show_volume(&mut self) {
        let sink = self.volume.client.sink();
        let config = &self.config.volume;
        let shown = sink.map(|sink| (face(config, &sink), symbol(config, &sink)));
        if shown != self.volume.shown {
            self.volume.shown = shown;
            self.dirty = true;
        }
    }

    /// Left runs the mixer, middle toggles mute.
    pub(super) fn volume_click(
        &mut self,
        button: u32,
        input: (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        match button {
            BTN_MIDDLE => self.volume.client.toggle_mute(),
            BTN_LEFT => {
                if let Some(command) = self.config.volume.command.clone() {
                    self.launch_shell(&command, Some(input), queue);
                }
            }
            _ => {}
        }
    }

    /// Notches of the wheel, negative for up.
    pub(super) fn volume_scroll(&mut self, notches: i32) {
        if notches != 0 {
            let config = &self.config.volume;
            self.volume.client.scroll(notches, config.step, config.max);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::volume::NORM;

    #[test]
    fn the_glyph_follows_level_mute_and_bluetooth() {
        let mut config = Config::default().volume;
        let mut sink = Sink {
            index: 0,
            name: Vec::new(),
            description: String::new(),
            volumes: vec![0],
            muted: false,
            bluetooth: false,
        };
        for (percent, icon) in [
            (0, 0),
            (33, 0),
            (34, 1),
            (66, 1),
            (67, 2),
            (100, 2),
            (150, 2),
        ] {
            sink.volumes = vec![NORM * percent / 100 + 1];
            assert_eq!(
                face(&config, &sink).mark,
                Mark::Glyph(config.icons[icon].clone()),
                "{percent}"
            );
        }
        sink.bluetooth = true;
        assert_eq!(
            face(&config, &sink).mark,
            Mark::Glyph(config.bluetooth_icon.clone())
        );
        sink.muted = true;
        assert_eq!(
            face(&config, &sink).mark,
            Mark::Glyph(config.muted_icon.clone())
        );
        assert_eq!(face(&config, &sink).color, config.muted_color);
        assert_eq!(face(&config, &sink).percentage, None);
        config.percentage = true;
        assert_eq!(face(&config, &sink).percentage.as_deref(), Some("150%"));
        (config.bluetooth_icon, sink.muted) = (String::new(), false);
        assert_eq!(
            face(&config, &sink).mark,
            Mark::Glyph(config.icons[2].clone())
        );
    }
}
