//! The on-screen display without Wayland: which changes it appears for, and what it looks like.
//! See `specs/035-osd/`.

use std::time::{Duration, Instant};

use crate::config;
use crate::scene::{Align, Op, Rect, Scene};
use crate::script::view::cut;
use crate::style::{Color, Paint, State};
use crate::symbols::Symbol;
use crate::text::{LineMetrics, Text};
use crate::tooltip;

/// A level and its mute, as the bar shows them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub percent: u32,
    pub muted: bool,
}

/// What has been asked for on the bar itself and is not yet confirmed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub level: bool,
    pub mute: bool,
}

/// One thing that is watched: the reading of the device `D`, and what the bar asked of it.
#[derive(Debug)]
pub struct Watched<D> {
    last: Option<(D, Reading)>,
    /// As at the last look: the answer to it may differ a little from what was asked, as
    /// hardware with few steps has it, and is not to be shown either.
    asked: Asked,
}

impl<D> Default for Watched<D> {
    fn default() -> Self {
        Self {
            last: None,
            asked: Asked::default(),
        }
    }
}

impl<D: PartialEq> Watched<D> {
    /// Takes what there is now and returns it if it is to be shown: the same device as before
    /// reads differently, and not because of the bar. A device that is new, or back, is only
    /// remembered. With `levels` off only a change of the mute counts.
    pub fn see(
        &mut self,
        now: Option<(D, Reading)>,
        asked: Asked,
        levels: bool,
    ) -> Option<Reading> {
        let ours = Asked {
            level: asked.level || self.asked.level,
            mute: asked.mute || self.asked.mute,
        };
        self.asked = asked;
        let before = std::mem::replace(&mut self.last, now);
        let (Some((device, old)), Some((same, new))) = (before, &self.last) else {
            return None;
        };
        if device != *same {
            return None;
        }
        let level = levels && old.percent != new.percent && !ours.level;
        let mute = old.muted != new.muted && !ours.mute;
        (level || mute).then_some(*new)
    }

    /// Whatever comes next is only remembered.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

/// How long a device that is new may still be given its stored level by the session manager.
const RESTORE: Duration = Duration::from_secs(2);
/// Devices remembered as not new; more than anybody switches between.
const KNOWN: usize = 16;

/// A sound device that is watched. A session manager restores the level of a device a moment
/// after it is there, at login or when headphones are plugged in: that is no change to show. So
/// what a new device says at first is only remembered.
#[derive(Debug, Default)]
pub struct Sound {
    watched: Watched<u32>,
    /// Those that have been the default since the server came, the latest last.
    known: Vec<u32>,
    /// When the latest of them was new.
    since: Option<Instant>,
}

impl Sound {
    /// As [`Watched::see`], at the time `at`.
    pub fn see(
        &mut self,
        now: Option<(u32, Reading)>,
        asked: Asked,
        levels: bool,
        at: Instant,
    ) -> Option<Reading> {
        match now {
            // The server may be gone, and another gives the same numbers to other devices.
            None => self.known.clear(),
            Some((device, _)) if !self.known.contains(&device) => {
                if self.known.len() == KNOWN {
                    self.known.remove(0);
                }
                self.known.push(device);
                self.since = Some(at);
            }
            Some(_) => {}
        }
        let news = self.watched.see(now, asked, levels);
        let settling = |since| at.saturating_duration_since(since) < RESTORE;
        news.filter(|_| !self.since.is_some_and(settling))
    }

    /// Whatever comes next is only remembered.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

/// Whether mains power has come or gone, from what UPower says one property after the other.
#[derive(Debug, Default)]
pub struct Mains {
    /// Running on battery, as last said; `None` without UPower or a battery.
    last: Option<bool>,
    /// The same before a change that has not been looked at again.
    before: Option<bool>,
}

/// What to do with the wait for the rest of what UPower has to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settle {
    Start,
    Stop,
    Keep,
}

impl Mains {
    /// Takes what UPower says now: whether it runs on battery, `None` without UPower or without
    /// a battery. Only a change from a known state is one.
    pub fn see(&mut self, on_battery: Option<bool>) -> Settle {
        let before = std::mem::replace(&mut self.last, on_battery);
        match (before, on_battery) {
            (_, None) => {
                self.before = None;
                Settle::Stop
            }
            (Some(before), Some(now)) if before != now => {
                if self.before.is_none() {
                    self.before = Some(before);
                    Settle::Start
                } else if self.before == Some(now) {
                    // And back again: nothing has happened.
                    self.before = None;
                    Settle::Stop
                } else {
                    Settle::Keep
                }
            }
            _ => Settle::Keep,
        }
    }

    /// Once the wait is over: whether there is a change to show.
    pub fn settled(&mut self) -> bool {
        let before = self.before.take();
        before.is_some() && before != self.last
    }

    /// Whether a change is still waited out.
    pub fn settling(&self) -> bool {
        self.before.is_some()
    }
}

/// What one display shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// A symbol, a level bar and the percentage. The symbol has a colour of its own where
    /// `tint` names one.
    Level {
        symbol: Symbol,
        reading: Reading,
        tint: Option<Color>,
    },
    /// The keyboard layout's short and full name, both cleaned.
    Layout { short: String, full: String },
}

/// `part` of `of` in a length of `length`, to whole pixels.
fn share(length: i32, part: u32, of: u32) -> i32 {
    let of = i64::from(of.max(1));
    let shared = (i64::from(length) * i64::from(part) * 2 + of) / (2 * of);
    i32::try_from(shared).unwrap_or(length).clamp(0, length)
}

fn flat(rect: Rect, color: Color) -> Op {
    Op::Box {
        rect,
        paint: Paint {
            fill: color,
            border: color,
        },
        border_width: 0,
        radius: 0,
    }
}

/// Of the names of a layout, in characters.
const MAX_SHORT: usize = 16;
const MAX_FULL: usize = 128;

/// What a layout's names are shown as: they come from outside.
pub fn layout(short: &str, full: &str) -> Shown {
    let clean = |text: &str, max| {
        let (text, _) = tooltip::prepare(text).unwrap_or_default();
        tooltip::one_line(&text, max)
    };
    Shown::Layout {
        short: clean(short, MAX_SHORT),
        full: clean(full, MAX_FULL),
    }
}

/// The display in a surface of `size` logical pixels: the symbol, the level bar and the number,
/// or the names of a layout.
pub fn scene(
    look: &config::Osd,
    shown: &Shown,
    size: (i32, i32),
    text: &mut Text,
    scale: u32,
) -> Scene {
    let (symbol, reading, tint) = match shown {
        Shown::Level {
            symbol,
            reading,
            tint,
        } => (*symbol, *reading, *tint),
        Shown::Layout { short, full } => return names(look, (short, full), size, text, scale),
    };
    let number = format!("{}%", reading.percent);
    // Room for three digits, so that a change moves nothing.
    let room = text
        .advance(&number, &look.font, scale)
        .max(text.advance("100%", &look.font, scale));
    let metrics = text.line_metrics(&look.font);
    lay_out(look, (symbol, reading, tint), size, &number, room, metrics)
}

/// The space around what the display shows.
fn padding(height: i32) -> i32 {
    (height / 4).max(4)
}

fn background(look: &config::Osd, (width, height): (i32, i32)) -> Scene {
    let mut scene = Scene::new();
    if let Some(background) = look.background {
        scene.push(Op::Box {
            rect: Rect {
                x: 0,
                y: 0,
                width,
                height,
            },
            paint: background.paint(State::Normal),
            border_width: background.border_width,
            radius: background.radius,
        });
    }
    scene
}

/// The short name and the full one, together in the middle; the full one is cut where there is
/// no room. They are two texts, so that one written from right to left stays in its place.
fn names(
    look: &config::Osd,
    (short, full): (&str, &str),
    size: (i32, i32),
    text: &mut Text,
    scale: u32,
) -> Scene {
    let (width, height) = size;
    let mut scene = background(look, size);
    let metrics = text.line_metrics(&look.font);
    let padding = padding(height);
    let room = (width - 2 * padding).max(0);
    let short = cut(text, short, &look.font, scale, room);
    let first = text.advance(&short, &look.font, scale).min(room);
    let gap = text.advance("  ", &look.font, scale).max(padding / 2);
    let left = room - first - gap;
    let full = if left > 0 && !full.is_empty() {
        cut(text, full, &look.font, scale, left)
    } else {
        String::new()
    };
    let second = text.advance(&full, &look.font, scale).min(left.max(0));
    let whole = first + if second > 0 { gap + second } else { 0 };
    let x = padding + (room - whole).max(0) / 2;
    for (name, x, width) in [(short, x, first), (full, x + first + gap, second)] {
        if width > 0 {
            scene.push(Op::Text {
                rect: Rect {
                    x,
                    y: (height - metrics.height) / 2,
                    width,
                    height: metrics.height,
                },
                text: name,
                font: look.font.clone(),
                color: look.color,
                align: Align::Left,
                baseline: metrics.ascent,
            });
        }
    }
    scene
}

/// [`scene`] with the text measured.
fn lay_out(
    look: &config::Osd,
    (symbol, reading, tint): (Symbol, Reading, Option<Color>),
    (width, height): (i32, i32),
    number: &str,
    room: i32,
    metrics: LineMetrics,
) -> Scene {
    let mut scene = background(look, (width, height));
    let Reading { percent, muted } = reading;
    let color = if muted { look.muted_color } else { look.color };
    let padding = padding(height);
    let side = (height * 3 / 5).max(8);
    scene.push(Op::Symbol {
        rect: Rect {
            x: padding,
            y: (height - side) / 2,
            width: side,
            height: side,
        },
        symbol,
        color: tint.unwrap_or(color),
    });
    let end = width - padding - room;
    scene.push(Op::Text {
        rect: Rect {
            x: end,
            y: (height - metrics.height) / 2,
            width: room,
            height: metrics.height,
        },
        text: number.to_owned(),
        font: look.font.clone(),
        color,
        align: Align::Right,
        baseline: metrics.ascent,
    });
    let thickness = (height / 7).max(4);
    let track = Rect {
        x: 2 * padding + side,
        y: (height - thickness) / 2,
        width: end - padding - (2 * padding + side),
        height: thickness,
    };
    if track.width <= 0 {
        return scene;
    }
    scene.push(flat(track, look.track_color));
    // The whole bar is 100 %, or the level where that is more.
    let whole = percent.max(100);
    let filled = share(track.width, percent, whole).max(i32::from(percent > 0));
    let within = share(track.width, percent.min(100), whole).min(filled);
    let parts = [
        (0, within, look.bar_color),
        (within, filled, look.over_color),
    ];
    for (from, to, color) in parts {
        if to > from {
            let color = if muted { look.muted_color } else { color };
            let rect = Rect {
                x: track.x + from,
                width: to - from,
                ..track
            };
            scene.push(flat(rect, color));
        }
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    const NO: Asked = Asked {
        level: false,
        mute: false,
    };
    const LEVEL: Asked = Asked {
        level: true,
        mute: false,
    };

    fn at(percent: u32) -> Option<(u32, Reading)> {
        Some((
            1,
            Reading {
                percent,
                muted: false,
            },
        ))
    }

    fn muted(percent: u32) -> Option<(u32, Reading)> {
        at(percent).map(|(d, r)| (d, Reading { muted: true, ..r }))
    }

    #[test]
    fn a_level_restored_to_a_new_device_is_not_shown() {
        let start = Instant::now();
        let ms = |ms| start + Duration::from_millis(ms);
        let reading = |percent| Reading {
            percent,
            muted: false,
        };
        let mut sound = Sound::default();
        let mut see = |device: Option<u32>, percent, at| {
            let now = device.map(|d| (d, reading(percent)));
            sound.see(now, Asked::default(), true, ms(at))
        };
        // At login: there, and then given its stored level.
        assert_eq!(see(Some(1), 100, 0), None);
        assert_eq!(see(Some(1), 40, 1999), None);
        // The same level again is no news once that is over, another is.
        assert_eq!(see(Some(1), 40, 2000), None);
        assert_eq!(see(Some(1), 45, 2100), Some(reading(45)));
        // Headphones, later: the same.
        assert_eq!(see(Some(2), 100, 10_000), None);
        assert_eq!(see(Some(2), 30, 10_500), None);
        assert_eq!(see(Some(2), 35, 12_000), Some(reading(35)));
        // Back to one that is known: its next change is shown at once.
        assert_eq!(see(Some(1), 45, 20_000), None);
        assert_eq!(see(Some(1), 50, 20_001), Some(reading(50)));
        // After a restart of the server the same number is a new device.
        assert_eq!(see(None, 0, 30_000), None);
        assert_eq!(see(Some(1), 100, 31_000), None);
        assert_eq!(see(Some(1), 50, 31_500), None);
        assert_eq!(see(Some(1), 55, 33_000), Some(reading(55)));
    }

    #[test]
    fn only_another_reading_of_the_same_device_is_shown() {
        let mut watched = Watched::default();
        // The first report, and the same again.
        assert_eq!(watched.see(at(40), NO, true), None);
        assert_eq!(watched.see(at(40), NO, true), None);
        assert_eq!(watched.see(at(45), NO, true), at(45).map(|a| a.1));
        assert_eq!(watched.see(muted(45), NO, true), muted(45).map(|a| a.1));
        // Another device, and back.
        assert_eq!(watched.see(Some((2, Reading::default())), NO, true), None);
        assert_eq!(watched.see(at(45), NO, true), None);
        // Gone, as while the sound server is, and back changed.
        assert_eq!(watched.see(None, NO, true), None);
        assert_eq!(watched.see(at(90), NO, true), None);
        watched.forget();
        assert_eq!(watched.see(at(10), NO, true), None);
    }

    #[test]
    fn what_the_bar_asks_is_not_shown_and_neither_is_the_answer() {
        let mut watched = Watched::default();
        watched.see(at(50), NO, true);
        assert_eq!(watched.see(at(55), LEVEL, true), None);
        assert_eq!(watched.see(at(60), LEVEL, true), None);
        // Confirmed a step short of what was asked.
        assert_eq!(watched.see(at(59), NO, true), None);
        // From now on it is the server's word again.
        assert_eq!(watched.see(at(59), NO, true), None);
        assert_eq!(watched.see(at(64), NO, true), at(64).map(|a| a.1));
    }

    #[test]
    fn a_mute_from_elsewhere_is_shown_while_a_level_is_asked_for() {
        let mut watched = Watched::default();
        watched.see(at(50), NO, true);
        watched.see(at(55), LEVEL, true);
        assert_eq!(watched.see(muted(55), LEVEL, true), muted(55).map(|a| a.1));
        // And the other way round.
        let mute = Asked {
            level: false,
            mute: true,
        };
        let mut watched = Watched::default();
        watched.see(at(50), NO, true);
        assert_eq!(watched.see(muted(50), mute, true), None);
        assert_eq!(watched.see(muted(40), mute, true), muted(40).map(|a| a.1));
    }

    #[test]
    fn without_levels_only_the_mute_counts() {
        let mut watched = Watched::default();
        watched.see(at(50), NO, false);
        assert_eq!(watched.see(at(80), NO, false), None);
        assert_eq!(watched.see(muted(80), NO, false), muted(80).map(|a| a.1));
        assert_eq!(watched.see(at(80), NO, false), at(80).map(|a| a.1));
    }

    fn ops(percent: u32, muted: bool) -> (Scene, config::Osd) {
        let look = Config::default().osd;
        let shown = (Symbol::Sun, Reading { percent, muted }, None);
        let metrics = LineMetrics {
            ascent: 11,
            height: 15,
        };
        let number = format!("{percent}%");
        (lay_out(&look, shown, (280, 44), &number, 36, metrics), look)
    }

    /// The boxes without a border: the track and what fills it.
    fn bars(scene: &Scene) -> Vec<(i32, i32, Color)> {
        scene
            .iter()
            .filter_map(|op| match op {
                Op::Box {
                    rect,
                    paint,
                    border_width: 0,
                    ..
                } => Some((rect.x, rect.width, paint.fill)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_bar_is_filled_to_the_level_and_marks_what_is_above_100() {
        let (scene, look) = ops(0, false);
        let empty = bars(&scene);
        assert_eq!(empty.len(), 1);
        let (x, width, color) = empty[0];
        assert_eq!(color, look.track_color);
        assert!(width > 100);

        let filled = |percent| bars(&ops(percent, false).0)[1..].to_vec();
        assert_eq!(filled(1)[0].1, (width + 50) / 100);
        assert_eq!(filled(50), [(x, (width + 1) / 2, look.bar_color)]);
        assert_eq!(filled(100), [(x, width, look.bar_color)]);
        // 150 %: two thirds of the bar are the first 100, the rest is above.
        let over = filled(150);
        assert_eq!(over[0], (x, share(width, 100, 150), look.bar_color));
        assert_eq!(over[1].0, x + over[0].1);
        assert_eq!(over[0].1 + over[1].1, width);
        assert_eq!(over[1].2, look.over_color);
        // Far beyond anything, nothing overflows.
        assert_eq!(filled(u32::MAX).iter().map(|p| p.1).sum::<i32>(), width);
    }

    #[test]
    fn muted_is_all_in_the_muted_colour() {
        let (scene, look) = ops(120, true);
        for (_, _, color) in &bars(&scene)[1..] {
            assert_eq!(*color, look.muted_color);
        }
        let colors: Vec<Color> = scene
            .iter()
            .filter_map(|op| match op {
                Op::Symbol { color, .. } | Op::Text { color, .. } => Some(*color),
                _ => None,
            })
            .collect();
        assert_eq!(colors, [look.muted_color, look.muted_color]);
    }

    #[test]
    fn a_tiny_display_has_no_bar_of_negative_width() {
        let look = Config::default().osd;
        let reading = Reading {
            percent: 50,
            muted: false,
        };
        let shown = (Symbol::Sun, reading, None);
        let scene = lay_out(&look, shown, (20, 20), "50%", 36, LineMetrics::default());
        assert!(bars(&scene).is_empty());
    }

    #[test]
    fn a_change_of_mains_is_one_from_a_known_state() {
        let mut mains = Mains::default();
        // The first word, and the same again.
        assert_eq!(mains.see(Some(true)), Settle::Keep);
        assert_eq!(mains.see(Some(true)), Settle::Keep);
        assert_eq!(mains.see(Some(false)), Settle::Start);
        assert!(mains.settling());
        assert_eq!(mains.see(Some(false)), Settle::Keep);
        assert!(mains.settled());
        assert!(!mains.settled());
        // And back within the wait: nothing.
        assert_eq!(mains.see(Some(true)), Settle::Start);
        assert_eq!(mains.see(Some(false)), Settle::Stop);
        assert!(!mains.settled());
        // UPower or the battery gone: what comes next is only remembered.
        assert_eq!(mains.see(Some(true)), Settle::Start);
        assert_eq!(mains.see(None), Settle::Stop);
        assert_eq!(mains.see(Some(false)), Settle::Keep);
        assert!(!mains.settled());
    }

    #[test]
    fn a_layouts_names_are_cleaned_and_bounded() {
        let long = "x".repeat(1000);
        let shown = layout("D\u{202e}E\n\u{7}", &format!("Ger\u{0}man\t{long}"));
        let Shown::Layout { short, full } = shown else {
            panic!("no layout");
        };
        assert_eq!(short, "DE");
        assert!(full.starts_with("German xxx"), "{full}");
        assert_eq!(full.chars().count(), MAX_FULL);
        assert!(full.ends_with('…'));
        assert_eq!(
            layout("\u{202e}", ""),
            Shown::Layout {
                short: String::new(),
                full: String::new()
            }
        );
    }

    #[test]
    fn long_and_odd_names_stay_within_the_display() {
        let look = Config::default().osd;
        let mut text = Text::default();
        let hebrew = "\u{5e2}\u{5d1}\u{5e8}\u{5d9}\u{5ea} ".repeat(30);
        let long = "German (no dead keys) ".repeat(20);
        for (short, full) in [
            ("DE", long.as_str()),
            ("IL", hebrew.as_str()),
            ("\u{10fffd}", "\u{10fffd}\u{e000}"),
            (long.as_str(), "German"),
        ] {
            for size in [(280, 44), (20, 20)] {
                let scene = scene(&look, &layout(short, full), size, &mut text, 180);
                for op in scene.iter() {
                    if let Op::Text { rect, .. } = op {
                        assert!(rect.x >= 0 && rect.x + rect.width <= size.0, "{op:?}");
                    }
                }
            }
        }
        let scene = scene(&look, &layout("DE", &long), (280, 44), &mut text, 120);
        let names: Vec<&String> = scene
            .iter()
            .filter_map(|op| match op {
                Op::Text { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        // Without fonts nothing has a width.
        if names.len() == 2 {
            assert_eq!(names[0], "DE");
            assert!(names[1].ends_with('…') && names[1].len() < long.len());
        }
    }
}
