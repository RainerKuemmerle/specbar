//! Tooltips, apart from Wayland: which item's is up, and what one looks like. Any item gets one
//! by having a text; titles and the like are untrusted.

use crate::config;
use crate::paint::physical;
use crate::scene::{Align, Op, Rect, Scene};
use crate::style::Background;
use crate::text::{Line, Text, pixels};

/// Of the text, in logical pixels; tint2 wraps at about this.
const MAX_WIDTH: i32 = 540;
const MAX_LINES: usize = 16;
const MAX_CHARS: usize = 1024;
const ELLIPSIS: char = '…';
/// Keeps the direction of a line that was taken out of a right-to-left paragraph.
const RIGHT_TO_LEFT_MARK: char = '\u{200f}';

/// Characters that reorder text, which only what a title says about itself should not.
fn is_direction_format(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Bounds the length of `text` and leaves no control character but the newline. Returns whether
/// something was cut off, or `None` if nothing visible is left.
pub fn prepare(text: &str) -> Option<(String, bool)> {
    let mut chars = text.chars().peekable();
    let mut clean = std::iter::from_fn(|| {
        loop {
            match chars.next()? {
                '\r' if chars.peek() == Some(&'\n') => {}
                '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}' => return Some('\n'),
                '\t' => return Some(' '),
                c if c.is_control() || is_direction_format(c) => {}
                c => return Some(c),
            }
        }
    })
    .skip_while(|c| *c == '\n');
    let kept: String = clean.by_ref().take(MAX_CHARS).collect();
    let cut = clean.any(|c| !c.is_whitespace());
    let kept = kept.trim_end();
    (!kept.is_empty()).then(|| (kept.to_owned(), cut))
}

/// `text` as one line of at most `max` characters, for a list.
pub fn one_line(text: &str, max: usize) -> String {
    let mut chars = text.chars().map(|c| match c {
        '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}' => ' ',
        c => c,
    });
    let mut line: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        line.pop();
        line.push(ELLIPSIS);
    }
    line
}

/// A tooltip: what to draw, and its size in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    pub scene: Scene,
    pub size: (i32, i32),
}

/// Lays `text` out for an output of `scale` 120ths. `None` if there is nothing to show.
pub fn tip(config: &config::Tooltip, text: &str, scale: u32, fonts: &mut Text) -> Option<Tip> {
    let (text, cut) = prepare(text)?;
    let size = pixels(config.font.size) * scale as f32 / crate::paint::UNSCALED as f32;
    let max = physical(MAX_WIDTH, scale);
    let mut lines = fonts.wrap(&text, &config.font, size, max as f32);
    let cut = cut || lines.len() > MAX_LINES;
    lines.truncate(MAX_LINES);
    let mut width = |line: &str| fonts.glyphs(line, &config.font, size, |_| {});
    let mut widest = 0;
    let count = lines.len();
    let lines: Vec<Line> = lines
        .into_iter()
        .enumerate()
        .map(|(n, mut line)| {
            let mark = if line.rtl { "\u{200f}" } else { "" };
            if cut && n + 1 == count {
                // Room for the ellipsis.
                while !line.text.is_empty()
                    && width(&format!("{mark}{}{ELLIPSIS}", line.text)) > max
                {
                    line.text.pop();
                }
                line.text.push(ELLIPSIS);
            }
            if line.rtl {
                line.text.insert(0, RIGHT_TO_LEFT_MARK);
            }
            widest = widest.max(width(&line.text));
            line
        })
        .collect();

    let metrics = fonts.line_metrics(&config.font);
    let border = config.background.map_or(0, |b| b.border_width as i32);
    // Up to a logical pixel that holds all of the widest line.
    let unscaled = crate::paint::UNSCALED as i32;
    let content = (widest * unscaled + scale as i32 - 1) / scale as i32;
    let short = content.min(count as i32 * metrics.height);
    let [x, y] = Background::popup_padding(config.background, config.padding, short);
    let size = (
        content + 2 * (border + x),
        count as i32 * metrics.height + 2 * (border + y),
    );
    let mut scene = Scene::new();
    if let Some(background) = config.background {
        scene.push(Op::Box {
            rect: Rect {
                x: 0,
                y: 0,
                width: size.0,
                height: size.1,
            },
            paint: background.normal,
            border_width: background.border_width,
            radius: background.radius,
        });
    }
    for (n, line) in lines.into_iter().enumerate() {
        scene.push(Op::Text {
            // With the padding, for glyphs of other fonts that reach beyond the line.
            rect: Rect {
                x: border + x,
                y: border + n as i32 * metrics.height,
                width: content,
                height: metrics.height + 2 * y,
            },
            text: line.text,
            font: config.font.clone(),
            color: config.color,
            align: if line.rtl { Align::Right } else { Align::Left },
            baseline: metrics.ascent + y,
        });
    }
    (size.0 > 0 && size.1 > 0).then_some(Tip { scene, size })
}

/// What [`Hover::update`] asks of the delay timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delay {
    /// Leave it as it is.
    Keep,
    Stop,
    /// Start it anew, in milliseconds.
    Start(u32),
}

/// Which item's tooltip is up, after the configured delays. Items are told apart by any key.
#[derive(Debug)]
pub struct Hover<K> {
    shown: Option<K>,
    /// What the running delay will show.
    pending: Option<Option<K>>,
}

impl<K> Default for Hover<K> {
    fn default() -> Self {
        Self {
            shown: None,
            pending: None,
        }
    }
}

impl<K: Copy + PartialEq> Hover<K> {
    pub fn shown(&self) -> Option<K> {
        self.shown
    }

    /// The pointer is on an item that has a text, or on none.
    pub fn update(&mut self, wanted: Option<K>, show: u32, hide: u32) -> Delay {
        let delay = match wanted {
            // While one is up, the next replaces it at once.
            Some(_) if self.shown.is_some() => 0,
            Some(_) => show,
            None if self.shown.is_none() => 0,
            None => hide,
        };
        if delay == 0 {
            (self.shown, self.pending) = (wanted, None);
            Delay::Stop
        } else if self.pending == Some(wanted) {
            Delay::Keep
        } else {
            self.pending = Some(wanted);
            Delay::Start(delay)
        }
    }

    /// The delay has passed.
    pub fn elapsed(&mut self) {
        if let Some(wanted) = self.pending.take() {
            self.shown = wanted;
        }
    }

    /// Hidden at once: a click, the wheel, or nothing left to tell.
    pub fn dismiss(&mut self) {
        (self.shown, self.pending) = (None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn control_and_direction_characters_go() {
        let prepared = |t| prepare(t).map(|(text, _)| text);
        assert_eq!(
            prepared("a\tb\r\nc\rd\u{2028}e\0\u{7}\u{1b}[0m"),
            Some("a b\nc\nd\ne[0m".to_owned())
        );
        assert_eq!(
            prepared("\u{202e}gpj.exe\u{2066}"),
            Some("gpj.exe".to_owned())
        );
        assert_eq!(prepared("\n\n x \n\n"), Some(" x".to_owned()));
        assert_eq!(prepared("שלום <b>&amp;"), Some("שלום <b>&amp;".to_owned()));
        for nothing in ["", " ", "\n\t\n", "\u{1}\u{202e}"] {
            assert_eq!(prepare(nothing), None, "{nothing:?}");
        }
    }

    #[test]
    fn long_texts_are_cut() {
        assert!(!prepare(&"é".repeat(MAX_CHARS)).unwrap().1);
        let (text, cut) = prepare(&"é".repeat(1 << 20)).unwrap();
        assert_eq!((text.chars().count(), cut), (MAX_CHARS, true));
    }

    #[test]
    fn a_list_entry_is_one_short_line() {
        assert_eq!(one_line("a\nb\u{2028}c", 5), "a b c");
        assert_eq!(one_line("abcdef", 5), "abcd…");
        assert_eq!(one_line("ééé", 3), "ééé");
    }

    /// Whatever fonts the machine has, or none.
    #[test]
    fn a_tip_is_bounded_and_grows_with_its_lines() {
        let config = Config::default().tooltip;
        let mut fonts = Text::default();
        for scale in [120, 180] {
            let one = tip(&config, "x", scale, &mut fonts).unwrap();
            let two = tip(&config, "x\ny", scale, &mut fonts).unwrap();
            assert!(two.size.1 > one.size.1, "{scale}");
            let many = tip(&config, &"row\n".repeat(100), scale, &mut fonts).unwrap();
            // the box and a line each
            assert_eq!(many.scene.len(), 1 + MAX_LINES, "{scale}");
            let Some(Op::Text { text, .. }) = many.scene.last() else {
                panic!("no text");
            };
            assert!(text.ends_with(ELLIPSIS), "{text:?}");
            let long = tip(&config, &"wide ".repeat(1000), scale, &mut fonts).unwrap();
            // border and padding
            assert!(long.size.0 <= MAX_WIDTH + 8, "{:?}", long.size);
        }
        assert_eq!(tip(&config, " ", 120, &mut fonts), None);
    }

    #[test]
    fn without_delays_at_once() {
        let mut hover = Hover::default();
        assert_eq!(hover.update(Some(1), 0, 0), Delay::Stop);
        assert_eq!(hover.shown(), Some(1));
        hover.update(Some(2), 0, 0);
        assert_eq!(hover.shown(), Some(2));
        hover.update(None, 0, 0);
        assert_eq!(hover.shown(), None);
    }

    #[test]
    fn delays_to_show_and_hide() {
        let mut hover = Hover::default();
        assert_eq!(hover.update(Some(1), 500, 100), Delay::Start(500));
        assert_eq!(hover.update(Some(1), 500, 100), Delay::Keep);
        // another item starts over
        assert_eq!(hover.update(Some(2), 500, 100), Delay::Start(500));
        assert_eq!(hover.shown(), None);
        hover.elapsed();
        assert_eq!(hover.shown(), Some(2));
        // while shown, the next one at once
        assert_eq!(hover.update(Some(3), 500, 100), Delay::Stop);
        assert_eq!(hover.shown(), Some(3));
        assert_eq!(hover.update(None, 500, 100), Delay::Start(100));
        assert_eq!(hover.update(None, 500, 100), Delay::Keep);
        assert_eq!(hover.shown(), Some(3));
        // back in time
        assert_eq!(hover.update(Some(4), 500, 100), Delay::Stop);
        assert_eq!(hover.shown(), Some(4));
        hover.update(None, 500, 100);
        hover.elapsed();
        assert_eq!(hover.shown(), None);
    }

    #[test]
    fn leaving_before_it_shows_and_dismissal() {
        let mut hover = Hover::default();
        hover.update(Some(1), 500, 100);
        assert_eq!(hover.update(None, 500, 100), Delay::Stop);
        hover.elapsed();
        assert_eq!(hover.shown(), None);
        hover.update(Some(1), 0, 100);
        hover.dismiss();
        assert_eq!(hover.shown(), None);
    }
    #[test]
    fn a_pill_of_a_tooltip_gets_only_the_room_that_its_height_asks_for() {
        let mut fonts = Text::default();
        let mut size = |radius| {
            let mut config = Config::default().tooltip;
            let mut background = config.background.unwrap_or_default();
            background.radius = radius;
            config.background = Some(background);
            tip(&config, "a line", 120, &mut fonts).unwrap().size
        };
        assert_eq!(size(4), size(0));
        // as round as it gets, and no wider or higher for a larger number
        assert_eq!(size(100), size(40));
        assert!(size(100).1 < size(0).1 + 12);
    }
}
