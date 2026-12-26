//! The sound devices and what records: what they are, the arithmetic of changing them, and the
//! changes not yet confirmed. Nothing about sockets or drawing here; `client.rs` talks to the
//! server and `view.rs` lays the panel out.

pub mod client;
pub mod protocol;
pub mod view;

use crate::i18n::{Key, Words};
use std::collections::HashMap;

/// PulseAudio's volume of 100 %.
pub const NORM: u32 = 0x10000;
/// And the largest volume there is.
const MAX_VOLUME: u32 = u32::MAX / 2;
/// PulseAudio's most.
pub const MAX_CHANNELS: usize = 32;

/// Of one list; a server with more is not believed beyond.
pub const MAX_DEVICES: usize = 64;
pub const MAX_STREAMS: usize = 128;

/// An output (sink) or an input (source).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Output,
    Input,
}

impl Kind {
    pub const ALL: [Self; 2] = [Self::Output, Self::Input];
}

/// A device as the server describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// Its identity; a server does not use one again.
    pub index: u32,
    pub name: Vec<u8>,
    pub description: String,
    /// One per channel; never empty.
    pub volumes: Vec<u32>,
    pub muted: bool,
    pub bluetooth: bool,
    /// An input that records what an output plays.
    pub monitor: bool,
}

impl Device {
    /// Of the loudest channel, as pavucontrol shows it.
    pub fn percent(&self) -> u32 {
        percent(&self.volumes)
    }

    /// What the tooltip says.
    pub fn tooltip(&self, words: &Words) -> String {
        let key = if self.muted {
            Key::VolumeMuted
        } else {
            Key::VolumePercent
        };
        let description = crate::tooltip::one_line(&self.description, 80);
        let percent = words.fill(key, &[("percent", &self.percent().to_string())]);
        format!("{description}\n{percent}")
    }
}

/// A program's stream that plays or records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stream {
    pub index: u32,
    /// The index of the device it plays to or records from.
    pub device: u32,
    /// [`protocol::NONE`] for a stream of the server's own.
    pub client: u32,
}

/// A stream that records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorder {
    pub stream: Stream,
    /// Of the program.
    pub name: String,
    /// Paused.
    pub corked: bool,
    /// Only shows a level, as mixers do.
    pub meter: bool,
}

/// What the server said, of as much as was asked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// The names of the default output and input.
    pub defaults: [Option<Vec<u8>>; 2],
    /// Outputs and inputs, monitors among them.
    pub devices: [Vec<Device>; 2],
    pub recorders: Vec<Recorder>,
}

pub fn percent(volumes: &[u32]) -> u32 {
    let loudest = volumes.iter().copied().max().unwrap_or(0).min(MAX_VOLUME);
    ((u64::from(loudest) * 100 + u64::from(NORM) / 2) / u64::from(NORM)) as u32
}

/// The percentage after `notches` of the wheel, negative for up. Up stops at `max`, and leaves
/// alone a volume that is above it already.
pub fn stepped(percent: u32, notches: i32, step: u32, max: u32) -> u32 {
    let by = notches.unsigned_abs().saturating_mul(step);
    if notches > 0 {
        percent.saturating_sub(by)
    } else if notches < 0 && percent < max {
        percent.saturating_add(by).min(max)
    } else {
        percent
    }
}

/// Volumes whose loudest is `percent`, in the proportions of `shape`; all equal if that is silent.
pub fn scaled(shape: &[u32], percent: u32) -> Vec<u32> {
    let norm = u64::from(NORM);
    let target = ((u64::from(percent) * norm + 50) / 100).min(u64::from(MAX_VOLUME));
    let loudest = u64::from(shape.iter().copied().max().unwrap_or(0));
    shape
        .iter()
        .map(|&v| match loudest {
            0 => target as u32,
            _ => ((u64::from(v) * target + loudest / 2) / loudest) as u32,
        })
        .collect()
}

/// A request that changes something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Write {
    Volume(Kind, u32, Vec<u32>),
    Mute(Kind, u32, bool),
    /// The device of this name is to be the default.
    Default(Kind, Vec<u8>),
}

/// What was asked of one device and is not yet confirmed.
#[derive(Debug)]
struct Change {
    kind: Kind,
    index: u32,
    volumes: Option<Vec<u32>>,
    mute: Option<bool>,
    /// Not yet sent.
    send_volumes: bool,
    send_mute: bool,
    /// The tag of the last write.
    last_write: u32,
}

/// A default asked for.
#[derive(Debug)]
struct Choice {
    name: Vec<u8>,
    send: bool,
    last_write: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Device(Kind, u32),
    Default(Kind),
}

/// The server's word, and what has been asked of it since. What is asked is shown at once, and
/// until a query sent after the last write has been answered; so a slow server neither makes a
/// number jump back nor gets more than one write at a time, of which the last one wins.
#[derive(Debug, Default)]
pub struct State {
    server: Snapshot,
    changes: Vec<Change>,
    choices: [Option<Choice>; 2],
    /// The tag of the write not yet acknowledged, and what it was for.
    in_flight: Option<(u32, Target)>,
    /// The channels of each device as they were when last audible, for after silence.
    shapes: HashMap<(Kind, u32), Vec<u32>>,
}

/// Tags wrap around; a later one is less than half the range ahead.
fn later(tag: u32, than: u32) -> bool {
    tag.wrapping_sub(than) < u32::MAX / 2
}

impl State {
    /// A device as it is to be shown.
    pub fn device(&self, kind: Kind, index: u32) -> Option<Device> {
        let mut device = self.server.devices[kind as usize]
            .iter()
            .find(|d| d.index == index)?
            .clone();
        self.apply(kind, &mut device);
        Some(device)
    }

    fn apply(&self, kind: Kind, device: &mut Device) {
        let change = self.change_of(kind, device.index);
        if let Some(change) = change {
            if let Some(volumes) = &change.volumes {
                device.volumes.clone_from(volumes);
            }
            device.muted = change.mute.unwrap_or(device.muted);
        }
    }

    fn change_of(&self, kind: Kind, index: u32) -> Option<&Change> {
        self.changes
            .iter()
            .find(|c| c.kind == kind && c.index == index)
    }

    /// The outputs, or the inputs that are not monitors, as they are to be shown.
    pub fn devices(&self, kind: Kind) -> Vec<Device> {
        self.server.devices[kind as usize]
            .iter()
            .filter(|d| !d.monitor)
            .map(|d| {
                let mut device = d.clone();
                self.apply(kind, &mut device);
                device
            })
            .collect()
    }

    /// Whether a level and a mute of this device have been asked for and are not yet confirmed.
    pub fn asked(&self, kind: Kind, index: u32) -> (bool, bool) {
        self.change_of(kind, index)
            .map_or((false, false), |c| (c.volumes.is_some(), c.mute.is_some()))
    }

    /// The default device, which may be one only just chosen; not a monitor.
    pub fn default_device(&self, kind: Kind) -> Option<Device> {
        let k = kind as usize;
        let name = self.choices[k]
            .as_ref()
            .map(|c| &c.name)
            .or(self.server.defaults[k].as_ref())?;
        let found = self.server.devices[k]
            .iter()
            .find(|d| d.name == *name && !d.monitor)?;
        self.device(kind, found.index)
    }

    /// The streams that record from a microphone, level meters and paused ones aside.
    pub fn recorders(&self) -> impl Iterator<Item = &Recorder> {
        let inputs = &self.server.devices[Kind::Input as usize];
        self.server.recorders.iter().filter(|r| {
            let from = inputs.iter().find(|d| d.index == r.stream.device);
            !r.corked && !r.meter && from.is_some_and(|d| !d.monitor)
        })
    }

    /// Whether this input records what is played.
    pub fn is_monitor(&self, index: u32) -> bool {
        let inputs = &self.server.devices[Kind::Input as usize];
        inputs.iter().any(|d| d.index == index && d.monitor)
    }

    /// The reply to the queries begun with `tag`.
    pub fn read(&mut self, snapshot: Snapshot, tag: u32) {
        self.server = snapshot;
        let devices = &self.server.devices;
        let there = |kind: Kind, index| devices[kind as usize].iter().any(|d| d.index == index);
        let writing = self.in_flight.map(|w| w.1);
        self.changes.retain(|c| {
            let settled =
                !c.send_volumes && !c.send_mute && writing != Some(Target::Device(c.kind, c.index));
            there(c.kind, c.index) && !(settled && later(tag, c.last_write))
        });
        for kind in Kind::ALL {
            let k = kind as usize;
            let gone = self.choices[k].as_ref().is_some_and(|c| {
                let settled = !c.send && writing != Some(Target::Default(kind));
                !devices[k].iter().any(|d| d.name == c.name) || settled && later(tag, c.last_write)
            });
            if gone {
                self.choices[k] = None;
            }
        }
        self.shapes.retain(|(kind, index), _| there(*kind, *index));
        for kind in Kind::ALL {
            for device in &devices[kind as usize] {
                if device.volumes.iter().any(|v| *v > 0) {
                    self.shapes
                        .insert((kind, device.index), device.volumes.clone());
                }
            }
        }
    }

    fn change(&mut self, kind: Kind, index: u32) -> &mut Change {
        let found = self
            .changes
            .iter()
            .position(|c| c.kind == kind && c.index == index);
        let at = found.unwrap_or_else(|| {
            self.changes.push(Change {
                kind,
                index,
                volumes: None,
                mute: None,
                send_volumes: false,
                send_mute: false,
                last_write: 0,
            });
            self.changes.len() - 1
        });
        &mut self.changes[at]
    }

    /// Sets the loudest channel of a device to `percent`, keeping the balance.
    pub fn set_percent(&mut self, kind: Kind, index: u32, percent: u32) {
        let Some(device) = self.device(kind, index) else {
            return;
        };
        if device.percent() == percent {
            return;
        }
        let silent = device.volumes.iter().all(|v| *v == 0);
        let shape = match self.shapes.get(&(kind, index)) {
            Some(shape) if silent && shape.len() == device.volumes.len() => shape,
            _ => &device.volumes,
        };
        let volumes = scaled(shape, percent);
        if percent > 0 {
            self.shapes.insert((kind, index), volumes.clone());
        }
        let change = self.change(kind, index);
        change.volumes = Some(volumes);
        change.send_volumes = true;
    }

    /// Notches of the wheel, negative for up.
    pub fn scroll(&mut self, kind: Kind, index: u32, notches: i32, step: u32, max: u32) {
        if let Some(device) = self.device(kind, index) {
            let next = stepped(device.percent(), notches, step, max);
            self.set_percent(kind, index, next);
        }
    }

    pub fn set_mute(&mut self, kind: Kind, index: u32, mute: bool) {
        if self.device(kind, index).is_some_and(|d| d.muted != mute) {
            let change = self.change(kind, index);
            change.mute = Some(mute);
            change.send_mute = true;
        }
    }

    /// Makes a device the default; `false` if it is already, or is not there.
    pub fn choose(&mut self, kind: Kind, index: u32) -> bool {
        let Some(device) = self.device(kind, index) else {
            return false;
        };
        if self.default_device(kind).is_some_and(|d| d.index == index) {
            return false;
        }
        self.choices[kind as usize] = Some(Choice {
            name: device.name,
            send: true,
            last_write: 0,
        });
        true
    }

    /// The write to send now with `tag`, if none is in flight.
    pub fn write(&mut self, tag: u32) -> Option<Write> {
        if self.in_flight.is_some() {
            return None;
        }
        for kind in Kind::ALL {
            if let Some(choice) = &mut self.choices[kind as usize]
                && std::mem::take(&mut choice.send)
            {
                choice.last_write = tag;
                self.in_flight = Some((tag, Target::Default(kind)));
                return Some(Write::Default(kind, choice.name.clone()));
            }
        }
        for change in &mut self.changes {
            let write = if std::mem::take(&mut change.send_mute) {
                change
                    .mute
                    .map(|m| Write::Mute(change.kind, change.index, m))
            } else if std::mem::take(&mut change.send_volumes) {
                let volumes = change.volumes.clone();
                volumes.map(|v| Write::Volume(change.kind, change.index, v))
            } else {
                None
            };
            if let Some(write) = write {
                change.last_write = tag;
                self.in_flight = Some((tag, Target::Device(change.kind, change.index)));
                return Some(write);
            }
        }
        None
    }

    /// A write is awaiting its reply.
    pub fn writing(&self) -> bool {
        self.in_flight.is_some()
    }

    /// Whether `tag` answers the write in flight. One refused is not so: what was asked of its
    /// target is dropped.
    pub fn answered(&mut self, tag: u32, refused: bool) -> bool {
        let Some((_, target)) = self.in_flight.filter(|w| w.0 == tag) else {
            return false;
        };
        self.in_flight = None;
        if refused {
            match target {
                Target::Device(kind, index) => {
                    self.changes
                        .retain(|c| !(c.kind == kind && c.index == index));
                }
                Target::Default(kind) => self.choices[kind as usize] = None,
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUT: Kind = Kind::Output;
    const IN: Kind = Kind::Input;

    fn device(index: u32, name: &str, volumes: &[u32]) -> Device {
        Device {
            index,
            name: name.as_bytes().to_vec(),
            description: "Speakers".to_owned(),
            volumes: volumes.to_vec(),
            muted: false,
            bluetooth: false,
            monitor: false,
        }
    }

    fn snapshot(default: &str, outputs: &[Device]) -> Snapshot {
        Snapshot {
            defaults: [Some(default.as_bytes().to_vec()), None],
            devices: [outputs.to_vec(), Vec::new()],
            recorders: Vec::new(),
        }
    }

    fn shown(state: &State) -> u32 {
        state.default_device(OUT).unwrap().percent()
    }

    #[test]
    fn percentages_round_and_come_back() {
        for p in 0..=200 {
            assert_eq!(percent(&scaled(&[1], p)), p);
        }
        assert_eq!(percent(&[]), 0);
        assert_eq!(percent(&[u32::MAX]), percent(&[MAX_VOLUME]));
        assert_eq!(scaled(&[1], u32::MAX), [MAX_VOLUME]);
    }

    #[test]
    fn steps_stop_at_the_limits_and_never_lower_on_the_way_up() {
        assert_eq!(stepped(50, -1, 5, 100), 55);
        assert_eq!(stepped(98, -1, 5, 100), 100);
        assert_eq!(stepped(100, -3, 5, 100), 100);
        assert_eq!(stepped(130, -1, 5, 100), 130);
        assert_eq!(stepped(130, 1, 5, 100), 125);
        assert_eq!(stepped(3, 1, 5, 100), 0);
        assert_eq!(stepped(100, -1, 5, 150), 105);
        assert_eq!(stepped(50, -100, u32::MAX, 100), 100);
        assert_eq!(stepped(50, 0, 5, 100), 50);
    }

    #[test]
    fn the_balance_is_kept_also_through_silence() {
        assert_eq!(scaled(&[NORM, NORM / 2], 50), [NORM / 2, NORM / 4]);
        assert_eq!(scaled(&[0, 0], 50), [NORM / 2, NORM / 2]);
        let mut state = State::default();
        state.read(snapshot("a", &[device(1, "a", &[NORM / 10, NORM / 20])]), 1);
        state.scroll(OUT, 1, 5, 5, 100);
        assert_eq!(state.device(OUT, 1).unwrap().volumes, [0, 0]);
        state.scroll(OUT, 1, -2, 5, 100);
        let volumes = state.device(OUT, 1).unwrap().volumes;
        assert_eq!(volumes, scaled(&[NORM / 10, NORM / 20], 10));
    }

    #[test]
    fn rapid_changes_send_one_write_at_a_time_and_never_jump_back() {
        let mut state = State::default();
        let at = |p| snapshot("a", &[device(1, "a", &scaled(&[1], p))]);
        state.read(at(50), 1);
        state.scroll(OUT, 1, -1, 5, 100);
        assert_eq!(
            state.write(2),
            Some(Write::Volume(OUT, 1, scaled(&[1], 55)))
        );
        for p in [60, 90, 70, 75] {
            state.set_percent(OUT, 1, p);
            assert_eq!(state.write(3), None);
        }
        assert_eq!(shown(&state), 75);
        // A query of before the write answers with the old value.
        state.read(at(50), 1);
        assert_eq!(shown(&state), 75);
        assert!(!state.answered(9, false));
        assert!(state.answered(2, false));
        // Only the last is sent.
        assert_eq!(
            state.write(4),
            Some(Write::Volume(OUT, 1, scaled(&[1], 75)))
        );
        assert!(state.answered(4, false));
        assert_eq!(state.write(5), None);
        state.read(at(55), 3);
        assert_eq!(shown(&state), 75);
        // Now it is the server's word again.
        state.read(at(74), 6);
        assert_eq!(shown(&state), 74);
    }

    #[test]
    fn a_device_that_goes_takes_what_was_asked_of_it_along() {
        let mut state = State::default();
        state.scroll(OUT, 1, -1, 5, 100);
        assert_eq!(state.write(1), None);
        let (a, b) = (device(1, "a", &[NORM / 2]), device(2, "b", &[NORM]));
        state.read(snapshot("a", &[a.clone(), b.clone()]), 1);
        state.set_percent(OUT, 1, 60);
        state.set_mute(OUT, 2, true);
        assert_eq!(
            state.write(2),
            Some(Write::Volume(OUT, 1, scaled(&[1], 60)))
        );
        state.read(snapshot("b", std::slice::from_ref(&b)), 3);
        assert_eq!(state.device(OUT, 1), None);
        assert!(state.answered(2, false));
        // The other's write is still wanted, and no other was made of the gone one.
        assert_eq!(state.write(4), Some(Write::Mute(OUT, 2, true)));
        assert!(state.answered(4, true));
        assert_eq!(state.default_device(OUT), Some(b));
        state.read(Snapshot::default(), 5);
        assert_eq!(state.default_device(OUT), None);
    }

    #[test]
    fn a_choice_is_shown_at_once_and_dropped_if_refused_or_gone() {
        let mut state = State::default();
        let both = [device(1, "a", &[NORM]), device(2, "b", &[NORM])];
        state.read(snapshot("a", &both), 1);
        assert!(!state.choose(OUT, 1));
        assert!(!state.choose(OUT, 7));
        assert!(state.choose(OUT, 2));
        assert_eq!(state.default_device(OUT).unwrap().index, 2);
        assert_eq!(state.write(2), Some(Write::Default(OUT, b"b".to_vec())));
        state.read(snapshot("a", &both), 1);
        assert_eq!(state.default_device(OUT).unwrap().index, 2);
        assert!(state.answered(2, true));
        assert_eq!(state.default_device(OUT).unwrap().index, 1);
        assert!(state.choose(OUT, 2));
        state.read(snapshot("a", &both[..1]), 3);
        assert_eq!(state.default_device(OUT).unwrap().index, 1);
        assert_eq!(state.write(4), None);
    }

    #[test]
    fn monitors_are_no_microphones_and_only_real_recording_counts() {
        let mut monitor = device(3, "a.monitor", &[NORM]);
        monitor.monitor = true;
        let recorder = |device, corked, meter| Recorder {
            stream: Stream {
                index: 0,
                device,
                client: 1,
            },
            name: "x".to_owned(),
            corked,
            meter,
        };
        let mut state = State::default();
        state.read(
            Snapshot {
                defaults: [None, Some(b"a.monitor".to_vec())],
                devices: [Vec::new(), vec![monitor, device(4, "mic", &[NORM])]],
                recorders: vec![
                    recorder(3, false, false),
                    recorder(4, true, false),
                    recorder(4, false, true),
                    recorder(9, false, false),
                ],
            },
            1,
        );
        assert_eq!(state.devices(IN).len(), 1);
        assert_eq!(state.default_device(IN), None);
        assert_eq!(state.recorders().count(), 0);
        state.server.recorders.push(recorder(4, false, false));
        assert_eq!(state.recorders().count(), 1);
    }

    #[test]
    fn the_tooltip() {
        let mut device = device(1, "a", &[NORM / 2]);
        assert_eq!(device.tooltip(&Words::english()), "Speakers\n50%");
        device.muted = true;
        device.description = "a\nb".to_owned();
        assert_eq!(device.tooltip(&Words::english()).lines().count(), 2);
        assert!(device.tooltip(&Words::english()).ends_with("\n50%, muted"));
    }
}
