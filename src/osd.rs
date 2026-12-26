//! The on-screen display without Wayland: which changes it appears for, and what it looks like.
//! See `specs/035-osd/`.

use crate::config;
use crate::scene::{Align, Op, Rect, Scene};
use crate::style::{Color, Paint, State};
use crate::symbols::Symbol;
use crate::text::{LineMetrics, Text};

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

/// What one display shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub symbol: Symbol,
    pub reading: Reading,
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
    }
}

/// The display in a surface of `size` logical pixels: the symbol, the level bar and the number.
pub fn scene(
    look: &config::Osd,
    shown: Shown,
    size: (i32, i32),
    text: &mut Text,
    scale: u32,
) -> Scene {
    let number = format!("{}%", shown.reading.percent);
    // Room for three digits, so that a change moves nothing.
    let room = text
        .advance(&number, &look.font, scale)
        .max(text.advance("100%", &look.font, scale));
    let metrics = text.line_metrics(&look.font);
    lay_out(look, shown, size, &number, room, metrics)
}

/// [`scene`] with the text measured.
fn lay_out(
    look: &config::Osd,
    shown: Shown,
    (width, height): (i32, i32),
    number: &str,
    room: i32,
    metrics: LineMetrics,
) -> Scene {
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
        });
    }
    let Reading { percent, muted } = shown.reading;
    let color = if muted { look.muted_color } else { look.color };
    let padding = (height / 4).max(4);
    let side = (height * 3 / 5).max(8);
    scene.push(Op::Symbol {
        rect: Rect {
            x: padding,
            y: (height - side) / 2,
            width: side,
            height: side,
        },
        symbol: shown.symbol,
        color,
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
        let shown = Shown {
            symbol: Symbol::Sun,
            reading: Reading { percent, muted },
        };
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
        let shown = Shown {
            symbol: Symbol::Sun,
            reading: Reading {
                percent: 50,
                muted: false,
            },
        };
        let scene = lay_out(&look, shown, (20, 20), "50%", 36, LineMetrics::default());
        assert!(bars(&scene).is_empty());
    }
}
