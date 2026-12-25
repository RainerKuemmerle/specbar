//! The battery of the bars: one for all of them, so that each command runs once, its glyph and
//! tooltip, and what a click does.

use zruntime::{Runtime, Shared};

use super::App;
use crate::battery::{self, Alert, Alerts, Battery, Reading, Status, Timing};
use crate::config::{self, Config, Item};
use crate::i18n::Words;
use crate::style::Color;
use crate::symbols::Symbol;

pub(super) struct BatteryState {
    /// Nothing more to start: it runs, or is not wanted.
    started: bool,
    pub(super) battery: Battery,
    alerts: Alerts,
    reading: Option<Reading>,
    tooltip: Option<String>,
}

impl BatteryState {
    pub(super) fn new(config: &Config) -> Self {
        Self {
            battery: Battery::off(),
            started: !config.shows(Item::Battery),
            alerts: Alerts::default(),
            reading: None,
            tooltip: None,
        }
    }

    /// For another configuration that changes whether a battery is shown. What has been warned
    /// of is kept; who is plugged in is not known once nothing watches.
    pub(super) fn renew(&mut self, config: &Config) {
        let mut alerts = std::mem::take(&mut self.alerts);
        alerts.update(None, 0);
        *self = Self::new(config);
        self.alerts = alerts;
    }

    /// Only once there is a bar to show it on, as the tray.
    fn start(&mut self, runtime: &Runtime<Shared>) {
        if !std::mem::replace(&mut self.started, true) {
            let address = battery::system_address();
            self.battery = Battery::new(runtime, address, Timing::default());
        }
    }

    /// The configured glyph, `None` where the bar draws the battery, its colour, and the symbol
    /// that says the same.
    pub(super) fn shown<'a>(
        &self,
        config: &'a config::Battery,
    ) -> Option<(Option<&'a str>, Symbol, Color)> {
        let reading = self.reading?;
        let (glyph, color) = glyph(config, reading);
        Some((glyph, symbol(config, reading), color))
    }

    pub(super) fn tooltip(&self) -> Option<String> {
        self.tooltip.clone()
    }

    /// The bar speaks another language now.
    pub(super) fn retext(&mut self, words: &Words) {
        let snapshot = self.battery.snapshot();
        self.tooltip = snapshot.and_then(|s| s.tooltip(words));
    }
}

/// The drawn battery for `reading`.
fn symbol(config: &config::Battery, reading: Reading) -> Symbol {
    let (percent, sign) = (reading.percent, config.sign_color);
    match reading.status {
        Status::Charging => Symbol::Charging { percent, sign },
        Status::Plugged => Symbol::Plugged { percent, sign },
        Status::Discharging | Status::Full => Symbol::Battery(percent),
    }
}

/// The glyph for `reading` and its colour, as waybar chooses them.
fn glyph(config: &config::Battery, reading: Reading) -> (Option<&str>, Color) {
    let percent = u32::from(reading.percent);
    match reading.status {
        Status::Charging => (config.charging_icon.as_deref(), config.color),
        Status::Plugged => (config.plugged_icon.as_deref(), config.color),
        Status::Discharging | Status::Full => {
            let count = config.icons.len();
            let step = (percent as usize * count / 100).min(count.saturating_sub(1));
            let color = if reading.status == Status::Full {
                config.color
            } else if percent <= config.critical {
                config.critical_color
            } else if percent <= config.warning {
                config.warning_color
            } else {
                config.color
            };
            (config.icons.get(step).map(String::as_str), color)
        }
    }
}

impl App {
    /// Takes over what UPower says, and runs the commands that it calls for.
    pub(super) fn update_battery(&mut self) {
        if self.ready && !self.outputs.is_empty() {
            self.battery.start(&self.runtime);
        }
        if !self.battery.battery.take_changed() {
            return;
        }
        let snapshot = self.battery.battery.snapshot();
        let config = &self.config.battery;
        // At most 100.
        let low = config.low as u8;
        for alert in self.battery.alerts.update(snapshot.as_ref(), low) {
            let command = match alert {
                Alert::Low => &config.low_command,
                Alert::AcConnected => &config.ac_connected_command,
                Alert::AcDisconnected => &config.ac_disconnected_command,
            };
            if let Some(command) = command {
                self.children.borrow_mut().shell(command);
            }
        }
        let reading = snapshot.as_ref().and_then(|s| s.reading());
        let tooltip = snapshot.as_ref().and_then(|s| s.tooltip(&self.words));
        if reading != self.battery.reading || tooltip != self.battery.tooltip {
            (self.battery.reading, self.battery.tooltip) = (reading, tooltip);
            // Redrawn only if the glyph or its colour differ.
            self.dirty = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glyph_and_colour_follow_level_and_state() {
        let config = Config::default().battery;
        let at = |percent, status| {
            let reading = Reading {
                percent,
                status,
                minutes: None,
            };
            let (glyph, color) = glyph(&config, reading);
            (glyph.unwrap().chars().next().unwrap() as u32, color)
        };
        let (green, orange, red) = (config.color, config.warning_color, config.critical_color);
        for (percent, code, color) in [
            (0, 0xf008e, red),
            (5, 0xf008e, red),
            (6, 0xf008e, orange),
            (10, 0xf007b, orange),
            (11, 0xf007b, green),
            (55, 0xf007f, green),
            (89, 0xf0082, green),
            (90, 0xf0079, green),
            (100, 0xf0079, green),
        ] {
            assert_eq!(
                at(percent, Status::Discharging),
                (code, color),
                "{percent} %"
            );
        }
        assert_eq!(at(3, Status::Charging), (0xf0084, green));
        assert_eq!(at(3, Status::Plugged), (0xf1e6, green));
        assert_eq!(at(3, Status::Full), (0xf008e, green));
    }

    #[test]
    fn without_icons_every_state_is_drawn_with_its_level() {
        let mut config = Config::default().battery;
        (config.icons, config.charging_icon, config.plugged_icon) = Default::default();
        let sign = config.sign_color;
        let at = |status| {
            let reading = Reading {
                percent: 7,
                status,
                minutes: None,
            };
            (glyph(&config, reading), symbol(&config, reading))
        };
        let (low, symbol_of) = at(Status::Discharging);
        assert_eq!(low, (None, config.warning_color));
        assert_eq!(symbol_of, Symbol::Battery(7));
        assert_eq!(at(Status::Full).1, Symbol::Battery(7));
        let charging = Symbol::Charging { percent: 7, sign };
        assert_eq!(at(Status::Charging), ((None, config.color), charging));
        let plugged = Symbol::Plugged { percent: 7, sign };
        assert_eq!(at(Status::Plugged), ((None, config.color), plugged));
    }
}
