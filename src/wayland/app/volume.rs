//! The sound of the bars: one connection for all of them, the items of the volume and of the
//! microphone in use, and what the mouse does on them.

use std::task::{Context, Poll};

use wayland_client::QueueHandle;
use zruntime::{Runtime, Shared};

use super::{App, BTN_LEFT, BTN_MIDDLE};
use crate::config::{self, Config, Item, OsdShow};
use crate::i18n::{Key, Words};
use crate::layout::{ItemId, Mark, VolumeFace};
use crate::symbols::Symbol;
use crate::volume::client::{Client, Timing, Want, server_address};
use crate::volume::{Device, Kind, Recorder};

pub(super) struct VolumeState {
    /// Nothing more to start: it runs, or is not wanted.
    started: bool,
    pub(super) client: Client,
    shown: Option<(VolumeFace, Symbol)>,
    /// The microphone, while something records from one.
    microphone: Option<(VolumeFace, Symbol)>,
}

/// What is to be known of the sound server: what the items and the on-screen display need, and
/// with `panel` all that the panel shows.
pub(super) fn want(config: &Config, panel: bool) -> Want {
    Want {
        output: config.shows(Item::Volume) || config.osd_shows(OsdShow::Volume),
        recording: config.shows(Item::MicrophoneInUse),
        panel,
        input: config.osd_shows(OsdShow::Microphone),
    }
}

/// Whether anything is about sound.
pub(super) fn wanted(config: &Config) -> bool {
    want(config, false) != Want::default()
}

impl VolumeState {
    pub(super) fn new(config: &Config) -> Self {
        Self {
            client: Client::off(),
            started: !wanted(config),
            shown: None,
            microphone: None,
        }
    }

    /// Only once there is a bar to show it on, as the tray.
    fn start(&mut self, runtime: &Runtime<Shared>, want: Want) {
        if !std::mem::replace(&mut self.started, true) {
            let address = server_address(|name| std::env::var(name).ok());
            self.client = Client::new(runtime, address, want, Timing::default());
        }
    }

    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        self.client.poll(cx)
    }

    /// The face with the configured glyph, and the symbol that says the same.
    pub(super) fn shown(&self) -> Option<(VolumeFace, Symbol)> {
        self.shown.clone()
    }

    pub(super) fn tooltip(&self, words: &Words) -> Option<String> {
        Some(self.client.sink()?.tooltip(words))
    }

    /// The same as [`Self::shown`] for the microphone in use.
    pub(super) fn microphone(&self) -> Option<(VolumeFace, Symbol)> {
        self.microphone.clone()
    }

    /// Who records.
    pub(super) fn microphone_tooltip(&self, words: &Words) -> Option<String> {
        let recorders = self.client.state().recorders();
        let names = names_of(recorders, words.text(Key::UnknownProgram));
        let title = words.text(Key::MicrophoneInUse);
        (!names.is_empty()).then(|| format!("{title}\n{}", names.join("\n")))
    }

    /// The inputs that are recorded from, as they are to be shown.
    fn recorded(&self) -> Vec<Device> {
        let state = self.client.state();
        let mut inputs: Vec<u32> = state.recorders().map(|r| r.stream.device).collect();
        inputs.sort_unstable();
        inputs.dedup();
        inputs
            .into_iter()
            .filter_map(|index| state.device(Kind::Input, index))
            .collect()
    }
}

/// Of the programs that record, each once.
fn names_of<'a>(recorders: impl Iterator<Item = &'a Recorder>, unknown: &str) -> Vec<String> {
    const MOST: usize = 8;
    let mut names: Vec<String> = Vec::new();
    for recorder in recorders {
        let clean = crate::tooltip::prepare(&recorder.name);
        let name = clean.map_or_else(|| unknown.to_owned(), |(name, _)| name);
        let name = crate::tooltip::one_line(&name, 60);
        if names.len() < MOST && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// What is drawn for `sink` where no font has its glyph.
pub(super) fn symbol(config: &config::Volume, sink: &Device) -> Symbol {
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
pub(super) fn face(config: &config::Volume, sink: &Device) -> VolumeFace {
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
        metrics: Default::default(),
        advances: [0; 2],
    }
}

impl App {
    /// Takes over what the sound server says.
    pub(super) fn update_volume(&mut self) {
        if self.ready && !self.outputs.is_empty() {
            self.volume.start(&self.runtime, want(&self.config, false));
        }
        if self.volume.client.take_changed() {
            self.show_volume();
            self.osd_sound();
            self.panel.changed = true;
        }
    }

    /// What is shown of the devices, as the configuration has it.
    pub(super) fn show_volume(&mut self) {
        let sink = self.volume.client.sink();
        let config = &self.config.volume;
        let shown = sink.map(|sink| (face(config, &sink), symbol(config, &sink)));
        let recorded = self.volume.recorded();
        let config = &self.config.microphone_in_use;
        let microphone = (!recorded.is_empty()).then(|| {
            let muted = recorded.iter().all(|d| d.muted);
            let (glyph, color) = if muted {
                (&config.muted_icon, config.muted_color)
            } else {
                (&config.icon, config.color)
            };
            let face = VolumeFace {
                mark: Mark::Glyph(glyph.clone()),
                color,
                percentage: None,
                metrics: Default::default(),
                advances: [0; 2],
            };
            (face, Symbol::Microphone(muted))
        });
        if shown != self.volume.shown || microphone != self.volume.microphone {
            self.volume.shown = shown;
            self.volume.microphone = microphone;
            self.dirty = true;
        }
    }

    /// Left opens the panel or runs the configured command, middle toggles mute.
    pub(super) fn volume_click(
        &mut self,
        item: ItemId,
        button: u32,
        input: (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        match button {
            BTN_MIDDLE => self.volume.client.change(|state| {
                if let Some(sink) = state.default_device(Kind::Output) {
                    state.set_mute(Kind::Output, sink.index, !sink.muted);
                }
            }),
            BTN_LEFT => match self.config.volume.command.clone() {
                Some(command) => self.launch_shell(&command, Some(input), queue),
                None => self.open_volume_panel(item, input, queue),
            },
            _ => {}
        }
    }

    /// Mutes the inputs that are recorded from, or, if all are, unmutes them.
    pub(super) fn microphone_click(&mut self, button: u32) {
        if button != BTN_LEFT {
            return;
        }
        let recorded = self.volume.recorded();
        let mute = recorded.iter().any(|d| !d.muted);
        self.volume.client.change(|state| {
            for device in &recorded {
                state.set_mute(Kind::Input, device.index, mute);
            }
        });
    }

    /// Notches of the wheel, negative for up.
    pub(super) fn volume_scroll(&mut self, notches: i32) {
        if notches != 0 {
            let config = &self.config.volume;
            let (step, max) = (config.step, config.max);
            self.volume.client.change(|state| {
                if let Some(sink) = state.default_device(Kind::Output) {
                    state.scroll(Kind::Output, sink.index, notches, step, max);
                }
            });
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
        let mut sink = Device {
            index: 0,
            monitor: false,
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
