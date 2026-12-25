//! The laptop battery: what UPower says about it, several of them as one, and when the commands
//! run. `upower` talks to the system bus, as one future that the bar's loop polls. Nothing here
//! knows about Wayland or drawing. See `specs/011-battery/`.

mod upower;

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use zruntime::{Runtime, Shared};

use crate::i18n::{Key, Words};

pub use self::upower::Timing;

/// Laptop batteries beyond this many are ignored.
pub const MAX_BATTERIES: usize = 8;
/// A longer time than this says nothing.
const MAX_SECONDS: i64 = 100 * 3600;
/// How far above `low` the level has to rise to warn again.
const REARM: u8 = 5;

/// UPower's numbers of `State`.
const CHARGING: u32 = 1;
const DISCHARGING: u32 = 2;
const EMPTY: u32 = 3;
const FULL: u32 = 4;

/// One battery that powers the machine, with values that have been checked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Device {
    /// 0 to 100.
    pub percentage: f64,
    /// UPower's `State`.
    pub state: u32,
    /// Seconds; 0 if unknown.
    pub time_to_empty: i64,
    pub time_to_full: i64,
    /// Wh and W; 0 if unknown.
    pub energy: f64,
    pub energy_full: f64,
    pub energy_rate: f64,
}

/// What UPower says now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub on_battery: bool,
    /// Empty on a machine without one.
    pub batteries: Vec<Device>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Charging,
    Discharging,
    Full,
    /// On mains, and neither charging nor full.
    Plugged,
}

/// All batteries as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// 0 to 100.
    pub percent: u8,
    pub status: Status,
    /// Until empty or full.
    pub minutes: Option<u32>,
}

/// A value that is finite and within `0..=max`, else 0.
fn sane(value: f64, max: f64) -> f64 {
    if value.is_finite() && (0.0..=max).contains(&value) {
        value
    } else {
        0.0
    }
}

impl Device {
    /// From the properties as sent. `None` without a percentage that is a number.
    pub fn checked(mut self) -> Option<Self> {
        if !self.percentage.is_finite() {
            return None;
        }
        self.percentage = self.percentage.clamp(0.0, 100.0);
        for seconds in [&mut self.time_to_empty, &mut self.time_to_full] {
            if !(0..=MAX_SECONDS).contains(seconds) {
                *seconds = 0;
            }
        }
        for energy in [
            &mut self.energy,
            &mut self.energy_full,
            &mut self.energy_rate,
        ] {
            *energy = sane(*energy, 1e6);
        }
        Some(self)
    }
}

impl Snapshot {
    /// `None` without a battery.
    pub fn reading(&self) -> Option<Reading> {
        let all = &self.batteries;
        let first = all.first()?;
        let sum = |value: fn(&Device) -> f64| all.iter().map(value).sum::<f64>();
        let percentage = if all.iter().all(|b| b.energy_full > 0.0) {
            100.0 * sum(|b| b.energy) / sum(|b| b.energy_full)
        } else {
            sum(|b| b.percentage) / all.len() as f64
        };
        let percent = percentage.clamp(0.0, 100.0).round() as u8;
        let any = |states: &[u32]| all.iter().any(|b| states.contains(&b.state));
        let status = if any(&[DISCHARGING, EMPTY]) {
            Status::Discharging
        } else if any(&[CHARGING]) {
            Status::Charging
        } else if all.iter().all(|b| b.state == FULL) {
            Status::Full
        } else if self.on_battery {
            Status::Discharging
        } else if percent == 100 {
            // As waybar: a full battery need not say that it is.
            Status::Full
        } else {
            Status::Plugged
        };
        let seconds = match status {
            Status::Discharging if all.len() == 1 => first.time_to_empty,
            Status::Charging if all.len() == 1 => first.time_to_full,
            Status::Discharging => estimate(all, DISCHARGING, |b| b.energy),
            Status::Charging => estimate(all, CHARGING, |b| b.energy_full - b.energy),
            Status::Full | Status::Plugged => 0,
        };
        let minutes = (60..=MAX_SECONDS)
            .contains(&seconds)
            .then_some((seconds / 60) as u32);
        Some(Reading {
            percent,
            status,
            minutes,
        })
    }
}

/// Seconds until the energy `left` of the batteries in `state` is moved at their rates.
fn estimate(all: &[Device], state: u32, left: impl Fn(&Device) -> f64) -> i64 {
    let those = || all.iter().filter(|b| b.state == state);
    let rate: f64 = those().map(|b| b.energy_rate).sum();
    let energy: f64 = all.iter().map(|b| left(b).max(0.0)).sum();
    if rate > 0.0 {
        (energy / rate * 3600.0) as i64
    } else {
        0
    }
}

impl Snapshot {
    /// The text of the tooltip: all batteries as one, then a line for each if there are several,
    /// in the order of the list. `None` without a battery.
    pub fn tooltip(&self, words: &Words) -> Option<String> {
        let mut text = self.reading()?.tooltip(words);
        if self.batteries.len() > 1 {
            for (number, battery) in (1..).zip(&self.batteries) {
                let line = words.fill(
                    Key::BatteryLine,
                    &[
                        ("number", &number.to_string()),
                        ("percent", &battery.percentage.round().to_string()),
                        ("state", words.text(self.state_of(battery))),
                    ],
                );
                text.push('\n');
                text.push_str(&line);
            }
        }
        Some(text)
    }

    /// What one of several batteries does.
    fn state_of(&self, battery: &Device) -> Key {
        match battery.state {
            CHARGING => Key::StateCharging,
            DISCHARGING | EMPTY => Key::StateDischarging,
            FULL => Key::StateFull,
            _ if self.on_battery => Key::StateNotInUse,
            _ if battery.percentage.round() >= 100.0 => Key::StateFull,
            _ => Key::StateNotCharging,
        }
    }
}

impl Reading {
    /// The first lines of the tooltip.
    pub fn tooltip(&self, words: &Words) -> String {
        let time = |minutes: u32| {
            let (hours, minutes) = (minutes / 60, (minutes % 60).to_string());
            let key = if hours == 0 {
                Key::TimeMinutes
            } else {
                Key::TimeHours
            };
            words.fill(key, &[("hours", &hours.to_string()), ("minutes", &minutes)])
        };
        let timed = |key: Key, minutes: u32| words.fill(key, &[("time", &time(minutes))]);
        let state = match (self.status, self.minutes) {
            (Status::Discharging, Some(m)) => timed(Key::BatteryDischargingLeft, m),
            (Status::Discharging, None) => words.text(Key::BatteryDischarging).to_owned(),
            (Status::Charging, Some(m)) => timed(Key::BatteryChargingUntil, m),
            (Status::Charging, None) => words.text(Key::BatteryCharging).to_owned(),
            (Status::Full, _) => words.text(Key::BatteryFull).to_owned(),
            (Status::Plugged, _) => words.text(Key::BatteryPlugged).to_owned(),
        };
        let percent = self.percent.to_string();
        let first = words.fill(Key::BatteryPercent, &[("percent", &percent)]);
        format!("{first}\n{state}")
    }
}

/// Something that a command is run for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alert {
    Low,
    AcConnected,
    AcDisconnected,
}

/// When to run the commands. It lives as long as the bar, so that neither a restart of UPower nor
/// a suspend repeats a warning.
#[derive(Debug, Default)]
pub struct Alerts {
    warned: bool,
    /// As last seen on this connection.
    on_battery: Option<bool>,
}

impl Alerts {
    /// What is new with `snapshot`; `None` while UPower is not there.
    pub fn update(&mut self, snapshot: Option<&Snapshot>, low: u8) -> Vec<Alert> {
        let mut alerts = Vec::new();
        let Some(snapshot) = snapshot else {
            self.on_battery = None;
            return alerts;
        };
        let before = self.on_battery.replace(snapshot.on_battery);
        let Some(reading) = snapshot.reading() else {
            return alerts;
        };
        if before.is_some_and(|before| before != snapshot.on_battery) {
            alerts.push(if snapshot.on_battery {
                Alert::AcDisconnected
            } else {
                Alert::AcConnected
            });
        }
        let discharging = reading.status == Status::Discharging;
        if reading.status == Status::Charging
            || (!snapshot.on_battery && !discharging)
            || reading.percent >= low.saturating_add(REARM)
        {
            self.warned = false;
        }
        if discharging && reading.percent <= low && !std::mem::replace(&mut self.warned, true) {
            alerts.push(Alert::Low);
        }
        alerts
    }
}

#[derive(Default)]
struct State {
    snapshot: Option<Snapshot>,
    changed: bool,
}

/// The connection to UPower, for the bar.
pub struct Battery {
    task: Option<Pin<Box<dyn Future<Output = ()>>>>,
    state: Rc<RefCell<State>>,
}

/// The address of the system bus.
pub fn system_address() -> String {
    std::env::var("DBUS_SYSTEM_BUS_ADDRESS")
        .ok()
        .filter(|a| !a.is_empty())
        .unwrap_or_else(|| "unix:path=/var/run/dbus/system_bus_socket".to_owned())
}

impl Battery {
    /// Watches UPower on the bus at `address`.
    ///
    /// Must be polled inside `zruntime::block_on`.
    pub fn new(runtime: &Runtime<Shared>, address: String, timing: Timing) -> Self {
        let state = Rc::<RefCell<State>>::default();
        let task = upower::run(runtime.clone(), address, timing, Rc::clone(&state));
        Self {
            task: Some(Box::pin(task)),
            state,
        }
    }

    /// No battery at all.
    pub fn off() -> Self {
        Self {
            task: None,
            state: Rc::default(),
        }
    }

    /// Ready once something has changed.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        if let Some(task) = &mut self.task
            && task.as_mut().poll(cx).is_ready()
        {
            self.task = None;
        }
        if self.state.borrow().changed {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }

    /// Whether [`Self::snapshot`] changed since the last call.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.state.borrow_mut().changed)
    }

    /// `None` without UPower.
    pub fn snapshot(&self) -> Option<Snapshot> {
        self.state.borrow().snapshot.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(percentage: f64, state: u32) -> Device {
        Device {
            percentage,
            state,
            ..Device::default()
        }
    }

    fn snapshot(on_battery: bool, batteries: &[Device]) -> Snapshot {
        Snapshot {
            on_battery,
            batteries: batteries.to_vec(),
        }
    }

    fn one(percentage: f64, state: u32) -> Snapshot {
        snapshot(state == DISCHARGING, &[device(percentage, state)])
    }

    #[test]
    fn the_tooltip_is_in_the_bars_language() {
        let german = Words::choose("de", |_| None);
        let two = snapshot(
            true,
            &[device(42.0, DISCHARGING), device(36.0, DISCHARGING)],
        );
        assert_eq!(
            two.tooltip(&german).unwrap(),
            "Akku 39\u{a0}%\nWird entladen\n\
             Akku 1: 42\u{a0}%, wird entladen\nAkku 2: 36\u{a0}%, wird entladen"
        );
    }

    #[test]
    fn hostile_values_are_bounded() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(device(bad, 2).checked(), None);
        }
        let checked = Device {
            percentage: 1e300,
            time_to_empty: i64::MAX,
            time_to_full: -5,
            energy: f64::NAN,
            energy_full: -1.0,
            energy_rate: 1e300,
            state: 99,
        }
        .checked()
        .unwrap();
        assert_eq!(
            checked,
            Device {
                percentage: 100.0,
                state: 99,
                ..Device::default()
            }
        );
        assert_eq!(device(-3.0, 2).checked().unwrap().percentage, 0.0);
        let odd = snapshot(false, &[checked]).reading().unwrap();
        assert_eq!((odd.status, odd.minutes), (Status::Full, None));
    }

    #[test]
    fn states_and_times() {
        let status = |on_battery, state| {
            snapshot(on_battery, &[device(50.0, state)])
                .reading()
                .unwrap()
                .status
        };
        assert_eq!(status(false, CHARGING), Status::Charging);
        assert_eq!(status(true, DISCHARGING), Status::Discharging);
        assert_eq!(status(true, EMPTY), Status::Discharging);
        assert_eq!(status(false, FULL), Status::Full);
        // At 100 % on mains there is nothing left to charge.
        let topped = snapshot(false, &[device(99.6, 5)]).reading().unwrap();
        assert_eq!(topped.status, Status::Full);
        for state in [0, 5, 6, 77] {
            assert_eq!(status(false, state), Status::Plugged, "{state}");
            assert_eq!(status(true, state), Status::Discharging, "{state}");
        }
        let timed = Device {
            time_to_empty: 7500,
            time_to_full: 2700,
            ..device(57.4, DISCHARGING)
        };
        let reading = snapshot(true, &[timed]).reading().unwrap();
        assert_eq!(
            reading.tooltip(&Words::english()),
            "Battery 57%\nDischarging, 2 h 5 min left"
        );
        let charging = Device {
            state: CHARGING,
            ..timed
        };
        let reading = snapshot(false, &[charging]).reading().unwrap();
        assert_eq!(
            reading.tooltip(&Words::english()),
            "Battery 57%\nCharging, 45 min until full"
        );
        assert_eq!(snapshot(false, &[]).reading(), None);
    }

    #[test]
    fn several_batteries_are_one() {
        let big = Device {
            energy: 30.0,
            energy_full: 60.0,
            energy_rate: 10.0,
            ..device(50.0, DISCHARGING)
        };
        let small = Device {
            energy: 20.0,
            energy_full: 20.0,
            ..device(100.0, FULL)
        };
        let reading = snapshot(true, &[big, small]).reading().unwrap();
        // 50 of 80 Wh, at 10 W.
        assert_eq!(reading.percent, 63);
        assert_eq!(reading.status, Status::Discharging);
        assert_eq!(reading.minutes, Some(300));
        let bare = [device(10.0, DISCHARGING), device(31.0, DISCHARGING)];
        let reading = snapshot(true, &bare).reading().unwrap();
        assert_eq!((reading.percent, reading.minutes), (21, None));
    }

    #[test]
    fn the_tooltip_has_a_line_for_each_of_several_batteries() {
        let one = snapshot(true, &[device(80.0, DISCHARGING)]);
        assert_eq!(
            one.tooltip(&Words::english()).unwrap(),
            "Battery 80%\nDischarging"
        );
        let two = snapshot(true, &[device(80.0, DISCHARGING), device(30.4, 6)]);
        assert_eq!(
            two.tooltip(&Words::english()).unwrap(),
            "Battery 55%\nDischarging\nBattery 1: 80%, discharging\nBattery 2: 30%, not in use"
        );
        let mains = [
            device(10.0, CHARGING),
            device(99.7, 0),
            device(50.0, 5),
            device(100.0, FULL),
        ];
        let text = snapshot(false, &mains).tooltip(&Words::english()).unwrap();
        let lines: Vec<&str> = text.lines().skip(2).collect();
        assert_eq!(
            lines,
            [
                "Battery 1: 10%, charging",
                "Battery 2: 100%, fully charged",
                "Battery 3: 50%, not charging",
                "Battery 4: 100%, fully charged",
            ]
        );
        assert_eq!(snapshot(false, &[]).tooltip(&Words::english()), None);
    }

    #[test]
    fn low_warns_once_per_discharge() {
        let mut alerts = Alerts::default();
        let mut see = |snapshot: &Snapshot| alerts.update(Some(snapshot), 10);
        assert_eq!(see(&one(50.0, DISCHARGING)), []);
        assert_eq!(see(&one(10.0, DISCHARGING)), [Alert::Low]);
        for level in [9.0, 11.0, 10.0, 14.0, 3.0] {
            assert_eq!(see(&one(level, DISCHARGING)), [], "{level}");
        }
        // Clearly above.
        assert_eq!(see(&one(15.0, DISCHARGING)), []);
        assert_eq!(see(&one(8.0, DISCHARGING)), [Alert::Low]);
        // Charging starts.
        assert_eq!(see(&one(8.0, CHARGING)), [Alert::AcConnected]);
        assert_eq!(
            see(&one(8.0, DISCHARGING)),
            [Alert::AcDisconnected, Alert::Low]
        );
    }

    #[test]
    fn a_start_when_low_warns_and_a_return_of_upower_does_not() {
        let mut alerts = Alerts::default();
        let low = one(4.0, DISCHARGING);
        assert_eq!(alerts.update(Some(&low), 10), [Alert::Low]);
        assert_eq!(alerts.update(None, 10), []);
        assert_eq!(alerts.update(Some(&low), 10), []);
        // Mains changed while UPower was away: not told.
        assert_eq!(alerts.update(None, 10), []);
        assert_eq!(alerts.update(Some(&one(4.0, CHARGING)), 10), []);
    }

    #[test]
    fn mains_changes_need_a_battery() {
        let mut alerts = Alerts::default();
        for on_battery in [false, true, false] {
            let none = snapshot(on_battery, &[]);
            assert_eq!(alerts.update(Some(&none), 10), []);
        }
        // On mains, yet the battery runs down: a weak charger.
        let weak = snapshot(false, &[device(5.0, DISCHARGING)]);
        assert_eq!(alerts.update(Some(&weak), 10), [Alert::Low]);
        assert_eq!(alerts.update(Some(&weak), 10), []);
    }
}
