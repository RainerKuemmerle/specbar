//! The `script:` items: which commands run, what their items show, and what the mouse does.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::task::{Context, Poll};

use wayland_client::QueueHandle;

use super::{App, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT};
use crate::config::{self, Item};
use crate::layout::{ItemId, ScriptFace, ScriptMark};
use crate::script::{Failure, Output, Spec};
use crate::text::Text;
use crate::tooltip;

const ELLIPSIS: char = '\u{2026}';

/// The longest start of `text`, with an ellipsis if it is not all, that `fits`.
fn cut(text: &str, mut fits: impl FnMut(&str) -> bool) -> String {
    if fits(text) {
        return text.to_owned();
    }
    let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    // How many characters stay.
    let (mut low, mut high) = (0, ends.len().saturating_sub(1));
    while low < high {
        let middle = (low + high).div_ceil(2);
        if fits(&format!("{}{ELLIPSIS}", &text[..ends[middle]])) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let end = ends.get(low).copied().unwrap_or(0);
    format!("{}{ELLIPSIS}", &text[..end])
}

/// `text` in at most `max` lines that fit, broken at spaces and at its newlines. A word that is
/// too long by itself is cut, and so is what has no line left.
fn wrap(text: &str, max: usize, mut fits: impl FnMut(&str) -> bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut left = false;
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let joined = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || fits(&joined) {
                line = joined;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        if lines.len() > max {
            left = true;
            break;
        }
    }
    left |= lines.len() > max;
    lines.truncate(max);
    let last = lines.len().wrapping_sub(1);
    for (i, line) in lines.iter_mut().enumerate() {
        if left && i == last {
            line.push(ELLIPSIS);
        }
        *line = cut(line, &mut fits);
    }
    lines
}

/// The one line of a horizontal bar.
fn single(text: &str, max: usize) -> Vec<String> {
    let line = tooltip::one_line(text.trim(), max);
    if line.is_empty() {
        Vec::new()
    } else {
        vec![line]
    }
}

/// The glyph that stands for `percentage`.
fn glyph<'a>(table: &'a config::Script, output: Option<&Output>) -> &'a str {
    match output.and_then(|o| o.percentage) {
        Some(percentage) if !table.glyphs.is_empty() => {
            let count = table.glyphs.len();
            let step = (percentage as usize * count / 100).min(count - 1);
            &table.glyphs[step]
        }
        _ => &table.glyph,
    }
}

/// The picture of an item: the output's icon, else its glyph, else the table's.
fn mark(table: &config::Script, output: Option<&Output>) -> Option<ScriptMark> {
    let icon = |name: &str| ScriptMark::Icon(Rc::from(name));
    let chosen = output.and_then(|o| {
        let glyph = o.glyph.clone().map(ScriptMark::Glyph);
        o.icon.as_deref().map(icon).or(glyph)
    });
    chosen.or_else(|| {
        if !table.icon.is_empty() {
            return Some(icon(&table.icon));
        }
        Some(glyph(table, output))
            .filter(|g| !g.is_empty())
            .map(|g| ScriptMark::Glyph(g.to_owned()))
    })
}

/// What a script's item shows in a bar of this kind: `width` is what a vertical bar has for it,
/// `None` in a horizontal one. `None` for nothing to show.
pub(super) fn face(
    table: &config::Script,
    (output, failed): (Option<&Output>, Option<&Failure>),
    width: Option<i32>,
    scale: u32,
    fonts: &mut Text,
) -> Option<ScriptFace> {
    let mark = mark(table, output);
    let mut text = output.map_or("", |o| o.text.as_str());
    // A failure is never invisible.
    if failed.is_some() && text.is_empty() && mark.is_none() {
        text = "!";
    }
    let lines = match width {
        Some(width) => wrap(text, table.max_lines as usize, |line| {
            fonts.advance(line, &table.font, scale) <= width
        }),
        None => single(text, table.max_length as usize),
    };
    if mark.is_none() && lines.is_empty() {
        return None;
    }
    let color = if failed.is_some() {
        table.failed_color
    } else {
        let classes = output.map_or(&[][..], |o| &o.classes);
        let state = classes.iter().rev().find_map(|c| table.states.get(c));
        state.copied().unwrap_or(table.color)
    };
    let metrics = [&table.glyph_font, &table.font].map(|font| fonts.line_metrics(font));
    let advances = if width.is_some() {
        [
            match &mark {
                Some(ScriptMark::Glyph(glyph)) => fonts.advance(glyph, &table.glyph_font, scale),
                _ => 0,
            },
            0,
        ]
    } else {
        let glyph = match &mark {
            Some(ScriptMark::Glyph(glyph)) => fonts.advance(glyph, &table.glyph_font, scale),
            _ => 0,
        };
        let widest = lines
            .iter()
            .map(|line| fonts.advance(line, &table.font, scale))
            .max();
        [glyph, widest.unwrap_or(0)]
    };
    Some(ScriptFace {
        mark,
        lines,
        color,
        metrics,
        advances,
    })
}

impl App {
    /// Runs the scripts that some bar shows, and no others.
    pub(super) fn sync_scripts(&mut self) {
        let mut wanted: BTreeMap<String, Spec> = BTreeMap::new();
        for output in &self.outputs {
            let Some(bar) = &output.bar else {
                continue;
            };
            let section = bar.section.and_then(|i| self.sections.get(i));
            let config = section.unwrap_or(&self.config);
            for item in config.leaves(&config.panel) {
                if let Item::Script(n) = item
                    && let Some(name) = config.script_items.get(n)
                    && let Some(table) = config.scripts.get(name)
                {
                    let mut spec = table.spec.clone();
                    let own = self.script_words.environment(name);
                    spec.environment = Rc::clone(own.unwrap_or(&self.script_environment));
                    wanted.insert(name.clone(), spec);
                }
            }
        }
        self.scripts.set(wanted);
    }

    pub(super) fn poll_scripts(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let ready = self.scripts.poll(cx);
        if ready.is_ready() {
            // Text of any content, as long as the bar runs.
            self.text.trim();
            self.dirty = true;
        }
        ready
    }

    /// The name of the script that `item` of the bar `bar` is.
    fn script_at(&self, bar: u32, item: ItemId) -> Option<&str> {
        match self.item_of(bar, item)? {
            Item::Script(n) => Some(self.config.script_items.get(n)?),
            _ => None,
        }
    }

    pub(super) fn script_tooltip(&self, bar: u32, item: ItemId) -> Option<String> {
        let name = self.script_at(bar, item)?;
        let (output, failed) = self.scripts.state(name);
        if let Some(why) = failed {
            return Some(why.tooltip(name, &self.words));
        }
        output
            .and_then(|o| o.tooltip.clone())
            .or_else(|| Some(self.config.scripts.get(name)?.tooltip.clone()))
    }

    pub(super) fn script_click(
        &mut self,
        bar: u32,
        item: ItemId,
        button: u32,
        input: (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        let Some(name) = self.script_at(bar, item).map(str::to_owned) else {
            return;
        };
        let Some(table) = self.config.scripts.get(&name) else {
            return;
        };
        // Without a command of its own, a left click opens what the output hands over.
        if button == BTN_LEFT && table.command.is_none() {
            return self.open_script_panel(item, &name, input, queue);
        }
        let command = match button {
            BTN_LEFT => &table.command,
            BTN_MIDDLE => &table.middle_command,
            BTN_RIGHT => &table.right_command,
            _ => return,
        };
        if let Some(command) = command.clone() {
            self.launch_shell(&command, Some(input), queue);
            self.scripts.poke(&name);
        }
    }

    /// One run of the command for each notch, negative for up.
    pub(super) fn script_scroll(
        &mut self,
        bar: u32,
        item: ItemId,
        notches: i32,
        queue: &QueueHandle<Self>,
    ) {
        let Some(name) = self.script_at(bar, item).map(str::to_owned) else {
            return;
        };
        let Some(table) = self.config.scripts.get(&name) else {
            return;
        };
        let command = if notches < 0 {
            &table.scroll_up_command
        } else {
            &table.scroll_down_command
        };
        if let Some(command) = command.clone() {
            for _ in 0..notches.unsigned_abs() {
                self.launch_shell(&command, None, queue);
            }
            self.scripts.poke(&name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Room for `n` characters.
    fn room(n: usize) -> impl FnMut(&str) -> bool {
        move |line| line.chars().count() <= n
    }

    #[test]
    fn a_vertical_bar_wraps_at_spaces_and_cuts_what_does_not_fit() {
        assert_eq!(wrap("12% 45\u{b0}C", 3, room(4)), ["12%", "45\u{b0}C"]);
        assert_eq!(wrap("a b c", 3, room(4)), ["a b", "c"]);
        assert_eq!(wrap("a\nb", 3, room(4)), ["a", "b"]);
        assert_eq!(wrap("abcdefgh", 3, room(4)), ["abc\u{2026}"]);
        assert_eq!(wrap("aa bb cc dd", 2, room(2)), ["aa", "b\u{2026}"]);
        assert_eq!(wrap("aa bb cc", 2, room(3)), ["aa", "bb\u{2026}"]);
        assert_eq!(wrap("a\nb\nc\nd", 2, room(9)), ["a", "b\u{2026}"]);
        assert_eq!(wrap("  ", 3, room(4)), [""; 0]);
        // Nothing fits: the ellipsis alone, and no hang.
        assert_eq!(wrap("abc", 1, room(0)), ["\u{2026}"]);
    }

    #[test]
    fn the_outputs_picture_wins_over_the_tables() {
        let text = "[script.a]\nexec = \"c\"\nicon = \"table\"";
        let config = config::Config::parse(text).unwrap();
        let table = &config.scripts["a"];
        let of = |json: &str| match mark(table, Some(&Output::of_line(json.as_bytes()))) {
            Some(ScriptMark::Icon(name)) => format!("icon {name}"),
            Some(ScriptMark::Glyph(glyph)) => format!("glyph {glyph}"),
            _ => "none".to_owned(),
        };
        assert_eq!(of("{}"), "icon table");
        assert_eq!(of(r#"{"glyph":"*"}"#), "glyph *");
        assert_eq!(of(r#"{"glyph":"*","icon":"own"}"#), "icon own");
    }

    #[test]
    fn a_horizontal_bar_has_one_line() {
        assert_eq!(single("a\nb", 9), ["a b"]);
        assert_eq!(single("abcdef", 4), ["abc\u{2026}"]);
        assert_eq!(single("", 4), [""; 0]);
    }
}
