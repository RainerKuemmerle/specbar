//! The brightness and keep-awake, which the bars share.

use std::task::{Context, Poll};

use wayland_client::QueueHandle;

use super::{App, BTN_LEFT};
use crate::brightness::{self, Backlight};
use crate::config::{self, Config, Item, OsdShow};
use crate::i18n::Key;
use crate::layout::{Mark, VolumeFace};

pub(super) struct BrightnessState {
    /// Nothing more to start: it runs, or is not wanted.
    started: bool,
    backlight: Option<Backlight>,
}

/// Whether the backlight is to be looked for: for its item or for the on-screen display.
pub(super) fn wanted(config: &Config) -> bool {
    config.shows(Item::Brightness) || config.osd_shows(OsdShow::Brightness)
}

impl BrightnessState {
    pub(super) fn new(config: &Config) -> Self {
        Self {
            started: !wanted(config),
            backlight: None,
        }
    }

    fn percent(&self) -> Option<u32> {
        self.backlight.as_ref()?.percent()
    }

    /// The level and whether the bar has asked for it.
    pub(super) fn level(&self) -> Option<(u32, bool)> {
        let backlight = self.backlight.as_ref()?;
        Some((backlight.percent()?, backlight.asked()))
    }

    /// `None` without a backlight.
    pub(super) fn face(&self, config: &config::Brightness) -> Option<VolumeFace> {
        let percent = self.percent()?;
        let count = config.icons.len();
        let step = (percent as usize * count / 100).min(count.saturating_sub(1));
        Some(VolumeFace {
            mark: Mark::Glyph(config.icons.get(step).cloned().unwrap_or_default()),
            color: config.color,
            percentage: config.percentage.then(|| format!("{percent}%")),
            metrics: Default::default(),
            advances: [0; 2],
        })
    }
}

/// Whether the session is kept from going idle. Lives as long as the process: a reload keeps it,
/// and a bar that is started again does not have it.
#[derive(Default)]
pub(super) struct KeepAwakeState {
    pub(super) on: bool,
}

pub(super) fn keep_awake_face(config: &config::KeepAwake, on: bool) -> VolumeFace {
    let (glyph, color) = if on {
        (&config.active_icon, config.active_color)
    } else {
        (&config.icon, config.color)
    };
    VolumeFace {
        mark: Mark::Glyph(glyph.clone()),
        color,
        percentage: None,
        metrics: Default::default(),
        advances: [0; 2],
    }
}

impl App {
    /// Looks for the backlight once there is a bar to show it on.
    pub(super) fn update_brightness(&mut self) {
        if self.ready && !self.outputs.is_empty() && !self.brightness.started {
            self.brightness.started = true;
            self.brightness.backlight = Some(Backlight::new(
                &self.runtime,
                &brightness::directory(),
                &self.config.brightness.device,
                crate::battery::system_address(),
            ));
            self.dirty = true;
        }
        self.osd_backlight();
    }

    pub(super) fn poll_brightness(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let Some(backlight) = &mut self.brightness.backlight else {
            return Poll::Pending;
        };
        let ready = backlight.poll(cx);
        if ready.is_ready() {
            self.dirty = true;
        }
        ready
    }

    /// Notches of the wheel, negative for up.
    pub(super) fn brightness_scroll(&mut self, notches: i32) {
        let config = &self.config.brightness;
        if let Some(backlight) = &mut self.brightness.backlight
            && notches != 0
        {
            backlight.scroll(notches, config.step, config.min);
            self.dirty = true;
        }
    }

    pub(super) fn brightness_click(
        &mut self,
        button: u32,
        input: (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        if button == BTN_LEFT
            && let Some(command) = self.config.brightness.command.clone()
        {
            self.launch_shell(&command, Some(input), queue);
        }
    }

    pub(super) fn brightness_tooltip(&self) -> Option<String> {
        let backlight = self.brightness.backlight.as_ref()?;
        let percent = backlight.percent()?.to_string();
        let text = self.words.fill(Key::Brightness, &[("percent", &percent)]);
        self.config.brightness.tooltip.then_some(text)
    }

    pub(super) fn keep_awake_click(&mut self, button: u32) {
        if button == BTN_LEFT {
            self.keep_awake.on = !self.keep_awake.on;
            self.dirty = true;
        }
    }

    pub(super) fn keep_awake_tooltip(&self) -> Option<String> {
        let key = if self.keep_awake.on {
            Key::KeepAwakeOn
        } else {
            Key::KeepAwakeOff
        };
        let text = self.words.text(key);
        self.config.keep_awake.tooltip.then(|| text.to_owned())
    }

    /// An inhibitor on every bar while keep-awake is on: a compositor may ignore one whose
    /// surface nobody sees, and an output that goes takes its bar's along.
    pub(super) fn sync_keep_awake(&mut self, queue: &QueueHandle<Self>) {
        let manager = self.globals.idle_inhibit.as_ref();
        let with = manager.filter(|_| self.keep_awake.on);
        for output in &mut self.outputs {
            if let Some(bar) = &mut output.bar {
                bar.inhibit(with.map(|manager| (manager, queue)));
            }
        }
    }
}
