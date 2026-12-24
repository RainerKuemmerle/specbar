//! The volume of the default output: what it is, the arithmetic of changing it, and the changes
//! not yet confirmed. Nothing about sockets or drawing here; `client.rs` talks to the server.

pub mod client;
pub mod protocol;

/// PulseAudio's volume of 100 %.
pub const NORM: u32 = 0x10000;
/// And the largest volume there is.
const MAX_VOLUME: u32 = u32::MAX / 2;
/// PulseAudio's most.
pub const MAX_CHANNELS: usize = 32;

/// An output as the server describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sink {
    pub index: u32,
    pub name: Vec<u8>,
    pub description: String,
    /// One per channel; never empty.
    pub volumes: Vec<u32>,
    pub muted: bool,
    pub bluetooth: bool,
}

impl Sink {
    /// Of the loudest channel, as pavucontrol shows it.
    pub fn percent(&self) -> u32 {
        percent(&self.volumes)
    }

    /// What the tooltip says.
    pub fn tooltip(&self) -> String {
        let muted = if self.muted { ", muted" } else { "" };
        let description = crate::tooltip::one_line(&self.description, 80);
        format!("{description}\n{}%{muted}", self.percent())
    }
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
    Volume(u32, Vec<u32>),
    Mute(u32, bool),
}

/// The default sink as last read, and what has been asked of it since. What is asked is shown at
/// once, and until a query sent after the last write has been answered; so a slow server neither
/// makes the number jump back nor gets more than one write at a time.
#[derive(Debug, Default)]
pub struct State {
    server: Option<Sink>,
    volumes: Option<Vec<u32>>,
    mute: Option<bool>,
    /// Not yet sent.
    send_volumes: bool,
    send_mute: bool,
    /// The tag of the write not yet acknowledged.
    in_flight: Option<u32>,
    last_write: u32,
    /// The channels as they were when last audible, for after silence.
    shape: Vec<u32>,
}

impl State {
    /// The sink as it is to be shown.
    pub fn shown(&self) -> Option<Sink> {
        let mut sink = self.server.clone()?;
        if let Some(volumes) = &self.volumes {
            sink.volumes.clone_from(volumes);
        }
        sink.muted = self.mute.unwrap_or(sink.muted);
        Some(sink)
    }

    /// The reply to the query sent with `tag`; `None` if there is no default sink.
    pub fn read(&mut self, sink: Option<Sink>, tag: u32) {
        let other = sink.as_ref().map(|s| s.index) != self.server.as_ref().map(|s| s.index);
        let settled = self.in_flight.is_none() && !self.send_volumes && !self.send_mute;
        // Tags wrap around; a later one is less than half the range ahead.
        let later = tag.wrapping_sub(self.last_write) < u32::MAX / 2;
        if other {
            self.forget();
        } else if settled && later {
            (self.volumes, self.mute) = (None, None);
        }
        self.server = sink;
        if let Some(sink) = &self.server
            && sink.volumes.iter().any(|v| *v > 0)
        {
            self.shape.clone_from(&sink.volumes);
        }
    }

    /// Drops what was asked: the sink is another, or refused it.
    pub fn forget(&mut self) {
        (self.volumes, self.mute) = (None, None);
        (self.send_volumes, self.send_mute) = (false, false);
    }

    /// Notches of the wheel, negative for up.
    pub fn scroll(&mut self, notches: i32, step: u32, max: u32) {
        let Some(sink) = self.shown() else {
            return;
        };
        let now = sink.percent();
        let next = stepped(now, notches, step, max);
        if next == now {
            return;
        }
        let silent = sink.volumes.iter().all(|v| *v == 0);
        let shape = if silent && self.shape.len() == sink.volumes.len() {
            &self.shape
        } else {
            &sink.volumes
        };
        let volumes = scaled(shape, next);
        if next > 0 {
            self.shape.clone_from(&volumes);
        }
        self.volumes = Some(volumes);
        self.send_volumes = true;
    }

    pub fn toggle_mute(&mut self) {
        if let Some(sink) = self.shown() {
            self.mute = Some(!sink.muted);
            self.send_mute = true;
        }
    }

    /// The write to send now with `tag`, if none is in flight.
    pub fn write(&mut self, tag: u32) -> Option<Write> {
        let index = self.server.as_ref()?.index;
        if self.in_flight.is_some() {
            return None;
        }
        let write = if std::mem::take(&mut self.send_mute) {
            Write::Mute(index, self.mute?)
        } else if std::mem::take(&mut self.send_volumes) {
            Write::Volume(index, self.volumes.clone()?)
        } else {
            return None;
        };
        self.in_flight = Some(tag);
        self.last_write = tag;
        Some(write)
    }

    /// A write is awaiting its reply.
    pub fn writing(&self) -> bool {
        self.in_flight.is_some()
    }

    /// Whether `tag` answers the write in flight.
    pub fn answered(&mut self, tag: u32) -> bool {
        let ours = self.in_flight == Some(tag);
        if ours {
            self.in_flight = None;
        }
        ours
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sink(volumes: &[u32]) -> Sink {
        Sink {
            index: 1,
            name: b"a".to_vec(),
            description: "Speakers".to_owned(),
            volumes: volumes.to_vec(),
            muted: false,
            bluetooth: false,
        }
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
        state.read(Some(sink(&[NORM / 10, NORM / 20])), 1);
        state.scroll(5, 5, 100);
        assert_eq!(state.shown().unwrap().volumes, [0, 0]);
        state.scroll(-2, 5, 100);
        let volumes = state.shown().unwrap().volumes;
        assert_eq!(volumes, scaled(&[NORM / 10, NORM / 20], 10));
    }

    #[test]
    fn rapid_scrolling_sends_one_write_at_a_time_and_never_jumps_back() {
        let mut state = State::default();
        state.read(Some(sink(&[NORM / 2])), 1);
        state.scroll(-1, 5, 100);
        assert_eq!(state.write(2), Some(Write::Volume(1, scaled(&[1], 55))));
        for _ in 0..4 {
            state.scroll(-1, 5, 100);
            assert_eq!(state.write(3), None);
        }
        assert_eq!(state.shown().unwrap().percent(), 75);
        // A query of before the write answers with the old value.
        state.read(Some(sink(&[NORM / 2])), 1);
        assert_eq!(state.shown().unwrap().percent(), 75);
        assert!(!state.answered(9));
        assert!(state.answered(2));
        // One write for the four notches.
        assert_eq!(state.write(4), Some(Write::Volume(1, scaled(&[1], 75))));
        assert!(state.answered(4));
        assert_eq!(state.write(5), None);
        state.read(Some(sink(&scaled(&[1], 55))), 3);
        assert_eq!(state.shown().unwrap().percent(), 75);
        // Now it is the server's word again.
        state.read(Some(sink(&scaled(&[1], 74))), 6);
        assert_eq!(state.shown().unwrap().percent(), 74);
    }

    #[test]
    fn another_sink_drops_what_was_asked_of_the_old_one() {
        let mut state = State::default();
        state.scroll(-1, 5, 100);
        state.toggle_mute();
        assert_eq!(state.write(1), None);
        state.read(Some(sink(&[NORM / 2])), 1);
        state.scroll(-1, 5, 100);
        state.toggle_mute();
        assert_eq!(state.write(2), Some(Write::Mute(1, true)));
        let mut other = sink(&[NORM]);
        other.index = 2;
        state.read(Some(other.clone()), 3);
        assert_eq!(state.shown(), Some(other));
        assert!(state.answered(2));
        assert_eq!(state.write(4), None);
        state.read(None, 5);
        assert_eq!(state.shown(), None);
    }

    #[test]
    fn the_tooltip() {
        let mut sink = sink(&[NORM / 2]);
        assert_eq!(sink.tooltip(), "Speakers\n50%");
        sink.muted = true;
        sink.description = "a\nb".to_owned();
        assert_eq!(sink.tooltip().lines().count(), 2);
        assert!(sink.tooltip().ends_with("\n50%, muted"));
    }
}
