//! The media item: one for all bars, what it shows of the player, and what the mouse does.

use std::task::{Context, Poll};

use zruntime::{Runtime, Shared};

use super::{App, BTN_LEFT};
use crate::config::{self, Config, Item};
use crate::layout::{ScriptFace, ScriptMark};
use crate::media::{Action, Media, Player, Status, Timing};
use crate::symbols::Symbol;
use crate::text::Text;
use crate::{tooltip, tray};

/// Wheel events closer to the one before than this, in milliseconds, are one gesture.
const GESTURE: u32 = 250;

/// One step for each gesture, so that a swipe does not skip ten tracks.
#[derive(Default)]
struct Gesture {
    /// The time of the last wheel event.
    last: Option<u32>,
    /// The direction that this gesture has stepped in.
    stepped: i32,
}

impl Gesture {
    fn event(&mut self, time: u32) {
        if self
            .last
            .is_none_or(|last| time.wrapping_sub(last) >= GESTURE)
        {
            self.stepped = 0;
        }
        self.last = Some(time);
    }

    /// The step that `notches` make, if the gesture has not made it yet.
    fn step(&mut self, notches: i32) -> Option<Action> {
        let direction = notches.signum();
        if direction == 0 || direction == self.stepped {
            return None;
        }
        self.stepped = direction;
        // Down is the next track.
        Some(if direction > 0 {
            Action::Next
        } else {
            Action::Previous
        })
    }
}

pub(super) struct MediaState {
    /// Nothing more to start: it runs, or is not wanted.
    started: bool,
    pub(super) media: Media,
    /// The player to show, as last taken from `media`.
    player: Option<Player>,
    gesture: Gesture,
}

impl MediaState {
    pub(super) fn new(config: &Config) -> Self {
        Self {
            media: Media::off(),
            started: !config.shows(Item::Media),
            player: None,
            gesture: Gesture::default(),
        }
    }

    pub(super) fn player(&self) -> Option<&Player> {
        self.player.as_ref()
    }

    /// Only once there is a bar to show it on, as the tray.
    fn start(&mut self, runtime: &Runtime<Shared>, config: &config::Media) {
        if !std::mem::replace(&mut self.started, true) {
            let exclude = config.exclude.clone();
            self.media = Media::new(runtime, tray::session_address(), exclude, Timing::default());
        }
    }

    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        self.media.poll(cx)
    }

    /// The time of a wheel event, wherever it is.
    pub(super) fn wheel(&mut self, time: u32) {
        self.gesture.event(time);
    }
}

/// What the item shows of `player` in a bar of this direction: the symbol alone in a vertical one.
pub(super) fn face(
    table: &config::Media,
    player: &Player,
    horizontal: bool,
    scale: u32,
    fonts: &mut Text,
) -> ScriptFace {
    let (glyph, symbol, color) = if player.status == Status::Playing {
        (&table.playing_icon, Symbol::Play, table.color)
    } else {
        (&table.paused_icon, Symbol::Pause, table.paused_color)
    };
    let mark = (!glyph.is_empty()).then(|| {
        if fonts.covers(glyph, &table.glyph_font) {
            ScriptMark::Glyph(glyph.clone())
        } else {
            ScriptMark::Symbol(symbol)
        }
    });
    let lines = if horizontal {
        vec![tooltip::one_line(&player.line(), table.max_length as usize)]
    } else {
        Vec::new()
    };
    let metrics = [&table.glyph_font, &table.font].map(|font| fonts.line_metrics(font));
    let glyph = match &mark {
        Some(ScriptMark::Glyph(glyph)) => fonts.advance(glyph, &table.glyph_font, scale),
        _ => 0,
    };
    let text = lines
        .first()
        .map_or(0, |line| fonts.advance(line, &table.font, scale));
    ScriptFace {
        mark,
        lines,
        color,
        metrics,
        advances: [glyph, text],
    }
}

impl App {
    /// Takes over what the players have to tell.
    pub(super) fn update_media(&mut self) {
        if self.ready && !self.outputs.is_empty() {
            self.media.start(&self.runtime, &self.config.media);
        }
        if self.media.media.take_changed() {
            self.media.player = self.media.media.shown();
            // Text of any content, as long as the bar runs.
            self.text.trim();
            self.dirty = true;
        }
    }

    pub(super) fn media_tooltip(&self) -> Option<String> {
        let player = self.media.player()?;
        self.config.media.tooltip.then(|| player.tooltip())
    }

    pub(super) fn media_click(&mut self, button: u32) {
        if button == BTN_LEFT
            && let Some(id) = self.media.player().map(|p| p.id)
        {
            self.media.media.send(id, Action::PlayPause);
        }
    }

    pub(super) fn media_scroll(&mut self, notches: i32) {
        if let Some(id) = self.media.player().map(|p| p.id)
            && let Some(action) = self.media.gesture.step(notches)
        {
            self.media.media.send(id, action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gesture_steps_once_in_each_direction() {
        let mut gesture = Gesture::default();
        let mut at = |time, notches| {
            gesture.event(time);
            gesture.step(notches)
        };
        assert_eq!(at(1000, 0), None);
        assert_eq!(at(1010, 1), Some(Action::Next));
        for time in [1020, 1200, 1449] {
            assert_eq!(at(time, 3), None, "the same swipe at {time}");
        }
        assert_eq!(at(1460, -1), Some(Action::Previous), "turned");
        assert_eq!(at(1710, -1), Some(Action::Previous), "after a rest");
        assert_eq!(at(u32::MAX, 1), Some(Action::Next));
        assert_eq!(at(100, 1), None, "the clock of events wraps");
    }
}
