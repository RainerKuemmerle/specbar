//! The window of the configuration's mistakes, apart from Wayland: what is kept of a report, and
//! how it is laid out. Each mistake has the pieces that `--check` writes of it, from
//! [`crate::config::report`], in a font of fixed width. Whole mistakes only: those that do not fit
//! are counted.

use std::ops::Range;

use crate::config::{self, Code, Font, Report};
use crate::i18n::{Key, Words};
use crate::paint::{UNSCALED, physical};
use crate::scene::{Align, Op, Rect, Scene};
use crate::script::view::cut;
use crate::style::{Background, Color, Paint};
use crate::text::{LineMetrics, Text, pixels};

/// Mistakes kept of a report: more than any screen holds.
const KEPT: usize = 100;
/// Characters kept of a file and place, of a line of the file, before what is wrong in it, and of
/// what would help. A line can be of any number of characters that take no room.
const MAX_AT: usize = 512;
const MAX_LINE: usize = 320;
const LINE_BEFORE: usize = 100;
const MAX_HELP: usize = 600;
const MAX_COMMAND: usize = 400;
/// The family of the font; its size is that of the menus.
const FAMILY: &str = "monospace";
/// Columns at most: the line of a mistake as `--check` writes it, with its number.
const COLUMNS: usize = 108;
/// Lines at most of the file and place, of the whole first line, of what would help, of the
/// count and of the command.
const AT_LINES: usize = 2;
const HEAD_LINES: usize = 6;
const HELP_LINES: usize = 6;
const COUNT_LINES: usize = 2;
const COMMAND_LINES: usize = 3;
/// Characters of the command that are kept at its start when it is cut in the middle.
const COMMAND_START: usize = 19;
/// Inside the popup's padding.
const INSET: i32 = 4;
const SEPARATOR: i32 = 9;

/// One mistake, as much of it as may be shown.
#[derive(Debug, PartialEq, Eq)]
struct Entry {
    at: String,
    words: String,
    code: Option<Code>,
    help: Option<String>,
}

/// What is kept of a report while the file is wrong.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct List {
    entries: Vec<Entry>,
    total: usize,
    /// There are more than were looked for.
    more: bool,
}

impl List {
    pub fn new(report: &Report) -> Self {
        let entries = report.mistakes.iter().take(KEPT);
        let entries = entries.map(|finding| Entry {
            at: shortened(&finding.at(), MAX_AT),
            words: finding.words(),
            code: finding.code().map(around),
            help: finding.hint().map(|help| shortened(&help, MAX_HELP)),
        });
        Self {
            entries: entries.collect(),
            total: report.mistakes.len(),
            more: report.more,
        }
    }
}

/// `text` of at most `most` characters, cut in the middle.
fn shortened(text: &str, most: usize) -> String {
    let count = text.chars().count();
    if count <= most {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let head = most / 3;
    let tail = &chars[count - (most - head - 1)..];
    chars[..head].iter().chain(&['…']).chain(tail).collect()
}

/// `code` with no more of its line than may be shown, around what is marked.
fn around(mut code: Code) -> Code {
    if code.line.chars().count() <= MAX_LINE {
        return code;
    }
    let before = code.line[..code.marked.start].char_indices().rev();
    let start = before
        .take(LINE_BEFORE)
        .last()
        .map_or(code.marked.start, |(at, _)| at);
    let end = code.line[start..]
        .char_indices()
        .nth(MAX_LINE)
        .map_or(code.line.len(), |(at, _)| start + at);
    let ellipsis = |cut: bool| if cut { "…" } else { "" };
    let prefix = ellipsis(start > 0);
    let moved = |at: usize| at.min(end) - start + prefix.len();
    code.marked = moved(code.marked.start)..moved(code.marked.end);
    code.line = format!(
        "{prefix}{}{}",
        &code.line[start..end],
        ellipsis(end < code.line.len())
    );
    code
}

/// The tables of the configuration that say how it looks.
#[derive(Clone, Copy)]
pub struct Looks<'a> {
    pub menu: &'a config::Menu,
    /// Of `error:` and of the carets.
    pub alert: Color,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub scene: Scene,
    pub size: (i32, i32),
    /// Mistakes that are in it, and those that are only counted.
    pub shown: usize,
    pub left: usize,
}

/// A part of a row, `x` from the left of the content.
enum Piece {
    Text { x: i32, text: String, color: Color },
    Carets { x: i32, from: i32, to: i32 },
}

type Row = Vec<Piece>;

/// How much a mistake may take.
#[derive(Clone, Copy)]
struct Limits {
    head: usize,
    help: usize,
}

const WHOLE: Limits = Limits {
    head: HEAD_LINES,
    help: HELP_LINES,
};

struct Layout<'a> {
    looks: Looks<'a>,
    words: &'a Words,
    command: &'a str,
    font: Font,
    metrics: LineMetrics,
    scale: u32,
    /// Of the content.
    width: i32,
    fonts: &'a mut Text,
    /// The hint with the command, by the lines it may take; laid out once.
    hints: [Option<Vec<String>>; COMMAND_LINES + 1],
}

impl Layout<'_> {
    fn advance(&mut self, text: &str) -> i32 {
        self.fonts.advance(text, &self.font, self.scale)
    }

    /// The size of the font and a logical length, both in physical pixels.
    fn size(&self) -> f32 {
        pixels(self.font.size) * self.scale as f32 / UNSCALED as f32
    }

    /// The width of `text` in physical pixels.
    fn measured(&mut self, text: &str) -> i32 {
        let size = self.size();
        self.fonts.span(text, &self.font, size, 0..0).1
    }

    fn lines(&mut self, text: &str, width: i32) -> Vec<String> {
        let size = self.size();
        // A pixel to spare for the rounding between logical and physical ones.
        let width = (physical(width.max(1), self.scale) - 1).max(1);
        let lines = self.fonts.wrap(text, &self.font, size, width as f32);
        lines.into_iter().map(|line| line.text).collect()
    }

    /// `text` in at most `most` lines of `width`, and whether something of it is left out.
    fn wrap(&mut self, text: &str, width: i32, most: usize) -> (Vec<String>, bool) {
        let mut lines = self.lines(text, width);
        if lines.len() <= most {
            return (lines, false);
        }
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            let ended = format!("{last}…");
            *last = cut(self.fonts, &ended, &self.font, self.scale, width);
        }
        (lines, true)
    }

    /// `text`, or as much of its start and end as `whole` of it fits into `most` lines.
    fn middle(
        &mut self,
        text: &str,
        start: usize,
        most: usize,
        whole: impl Fn(&str) -> String,
    ) -> (String, bool) {
        let width = self.width;
        if self.lines(&whole(text), width).len() <= most {
            return (whole(text), false);
        }
        let chars: Vec<char> = text.chars().collect();
        let candidate = |kept: usize| -> String {
            let head = (kept / 3).max(start.min(kept));
            let tail = &chars[chars.len() - (kept - head)..];
            let mut short: String = chars[..head].iter().collect();
            short.push('…');
            short.extend(tail);
            whole(&short)
        };
        let (mut fits, mut over) = (0, chars.len());
        while over - fits > 1 {
            let kept = (fits + over) / 2;
            if self.lines(&candidate(kept), width).len() <= most {
                fits = kept;
            } else {
                over = kept;
            }
        }
        (candidate(fits), true)
    }

    /// The first line of a mistake: the place, `error:` in the alert colour, and the words.
    fn head(&mut self, entry: &Entry, most: usize, rows: &mut Vec<Row>) -> bool {
        const KIND: &str = "error:";
        let (at, cut_at) = if entry.at.is_empty() {
            (String::new(), false)
        } else {
            let (at, cut) = self.middle(&entry.at, 0, AT_LINES.min(most), str::to_owned);
            (format!("{at} "), cut)
        };
        let full = format!("{at}{KIND} {}", entry.words);
        let kind = at.len()..at.len() + KIND.len();
        let (lines, cut_words) = self.wrap(&full, self.width, most);
        let mut from = 0;
        for line in lines {
            // Where the line is in the whole, to colour what of it is the kind.
            let whole = line.strip_suffix('…').unwrap_or(&line);
            let start = full[from..].find(whole).map(|found| from + found);
            let marked = start.map_or(0..0, |start| {
                from = start + whole.len();
                let inside = |at: usize| at.clamp(start, start + whole.len()) - start;
                inside(kind.start)..inside(kind.end)
            });
            let color = self.looks.menu.color;
            let mut row = Vec::new();
            let parts = [
                (0..marked.start, color),
                (marked.clone(), self.looks.alert),
                (marked.end..line.len(), color),
            ];
            for (range, color) in parts {
                if let Some(text) = line.get(range.clone()).filter(|t| !t.is_empty()) {
                    let x = self.advance(&line[..range.start]);
                    let text = text.to_owned();
                    row.push(Piece::Text { x, text, color });
                }
            }
            rows.push(row);
        }
        cut_at || cut_words
    }

    /// `line` cut to `room` physical pixels, with what is marked still in it: the line, what is
    /// marked in it now and whether something was cut.
    fn narrow(&mut self, code: &Code, room: i32) -> (String, Range<usize>, bool) {
        let (line, marked) = (code.line.as_str(), code.marked.clone());
        // For a caret after the end.
        let after = if marked.start >= line.len() {
            self.measured("^")
        } else {
            0
        };
        if self.measured(line) + after <= room {
            return (line.to_owned(), marked, false);
        }
        let starts: Vec<usize> = line
            .char_indices()
            .map(|(at, _)| at)
            .chain([line.len()])
            .take_while(|at| *at <= marked.start)
            .collect();
        let prefix = |start: usize| if start > 0 { "…" } else { "" };
        // The first start of which `fits` holds, or what is marked.
        let mut first = |fits: &mut dyn FnMut(&mut Self, usize) -> bool| {
            let (mut low, mut high) = (0, starts.len() - 1);
            while low < high {
                let middle = (low + high) / 2;
                if fits(self, starts[middle]) {
                    high = middle;
                } else {
                    low = middle + 1;
                }
            }
            starts[low]
        };
        // Some of what comes before the mark, or more of it where the line ends soon.
        let context = first(&mut |layout, start| {
            let text = format!("{}{}", prefix(start), &line[start..marked.start]);
            layout.measured(&text) <= room / 3
        });
        let tail = first(&mut |layout, start| {
            let text = format!("{}{}", prefix(start), &line[start..]);
            layout.measured(&text) + after <= room
        });
        let start = context.min(tail);
        let prefix = prefix(start);
        let mut end = line.len();
        let mut shown = format!("{prefix}{}", &line[start..]);
        if self.measured(&shown) + after > room {
            let ends: Vec<usize> = line
                .char_indices()
                .map(|(at, _)| at)
                .filter(|at| *at > marked.start)
                .collect();
            let (mut fits, mut over) = (0, ends.len());
            while over - fits > 1 {
                let middle = (fits + over) / 2;
                let text = format!("{prefix}{}…", &line[start..ends[middle]]);
                if self.measured(&text) <= room {
                    fits = middle;
                } else {
                    over = middle;
                }
            }
            end = ends.get(fits).copied().unwrap_or(line.len());
            let suffix = if end < line.len() { "…" } else { "" };
            shown = format!("{prefix}{}{suffix}", &line[start..end]);
        }
        let moved = |at: usize| at.min(end) - start + prefix.len();
        (shown, moved(marked.start)..moved(marked.end), true)
    }

    /// The line of a mistake, and the carets under it.
    fn code(&mut self, code: &Code, rows: &mut Vec<Row>) -> bool {
        let number = code.number.to_string();
        let gutter = format!("  {number} | ");
        let blank = format!("  {} | ", " ".repeat(number.len()));
        let x = self.advance(&gutter);
        let room = physical(self.width - x, self.scale) - 1;
        let (line, marked, cut) = self.narrow(code, room);
        let size = self.size();
        let (from, to) = self.fonts.span(&line, &self.font, size, marked);
        let dim = self.looks.menu.disabled_color;
        let color = self.looks.menu.color;
        rows.push(vec![
            Piece::Text {
                x: 0,
                text: gutter,
                color: dim,
            },
            Piece::Text {
                x,
                text: line,
                color,
            },
        ]);
        rows.push(vec![
            Piece::Text {
                x: 0,
                text: blank,
                color: dim,
            },
            Piece::Carets { x, from, to },
        ]);
        cut
    }

    /// The rows of a mistake, and whether something of it is left out.
    fn entry(&mut self, entry: &Entry, limits: Limits) -> (Vec<Row>, bool) {
        let mut rows = Vec::new();
        let mut left_out = self.head(entry, limits.head, &mut rows);
        if let Some(code) = &entry.code {
            left_out |= self.code(code, &mut rows);
        }
        if let Some(help) = &entry.help {
            const PREFIX: &str = "   = ";
            let x = self.advance(PREFIX);
            let (lines, cut) = self.wrap(help, self.width - x, limits.help);
            left_out |= cut || limits.help == 0;
            for (n, text) in lines.into_iter().enumerate() {
                let mut row = vec![Piece::Text {
                    x,
                    text,
                    color: self.looks.menu.color,
                }];
                if n == 0 {
                    row.push(Piece::Text {
                        x: 0,
                        text: PREFIX.to_owned(),
                        color: self.looks.menu.disabled_color,
                    });
                }
                rows.push(row);
            }
        }
        (rows, left_out)
    }

    /// The command that shows all, with the words before it.
    fn hint(&mut self, most: usize) -> Vec<String> {
        if let Some(lines) = &self.hints[most] {
            return lines.clone();
        }
        let (words, command) = (self.words, self.command);
        let hint = |command: &str| words.fill(Key::MistakeHint, &[("command", command)]);
        let (hint, _) = self.middle(command, COMMAND_START, most, hint);
        let (lines, _) = self.wrap(&hint, self.width, most + 1);
        self.hints[most] = Some(lines.clone());
        lines
    }

    /// What stands below the mistakes if not all is shown: how many are not, and the command
    /// that shows all.
    fn footer(&mut self, left: usize, more: bool, command_lines: usize) -> Vec<Row> {
        let mut rows = Vec::new();
        let row = |text, color| vec![Piece::Text { x: 0, text, color }];
        if left > 0 || more {
            // Where more were not looked for, there is at least one.
            let (key, count) = if more {
                (Key::MistakesLeftLeast, left.max(1))
            } else {
                (Key::MistakesLeft, left)
            };
            let text = self.words.counted(key, count as u64);
            let (lines, _) = self.wrap(&text, self.width, COUNT_LINES);
            let color = self.looks.menu.color;
            rows.extend(lines.into_iter().map(|line| row(line, color)));
        }
        let lines = self.hint(command_lines);
        let color = self.looks.menu.color;
        rows.extend(lines.into_iter().map(|line| row(line, color)));
        rows
    }

    fn height(&self, rows: &[Row]) -> i32 {
        rows.len() as i32 * self.metrics.height
    }

    /// Between two mistakes.
    fn gap(&self) -> i32 {
        self.metrics.height / 2
    }

    /// The mistakes and the footer that go into `room`: at least the first mistake, shortened
    /// if need be.
    fn fit(&mut self, list: &List, room: i32) -> (Vec<Vec<Row>>, Vec<Row>) {
        // All of them, without a footer.
        let mut blocks = Vec::new();
        let mut cuts = Vec::new();
        let mut used = 0;
        let mut left_out = false;
        for entry in &list.entries {
            let (rows, cut) = self.entry(entry, WHOLE);
            used += self.height(&rows) + if blocks.is_empty() { 0 } else { self.gap() };
            left_out |= cut;
            cuts.push(cut);
            blocks.push(rows);
            if used > room {
                break;
            }
        }
        if used <= room && blocks.len() == list.total && !list.more && !left_out {
            return (blocks, Vec::new());
        }
        // As many as go above the footer.
        let mut footer = Vec::new();
        let (mut used, mut left_out, mut fitting) = (0, false, 0);
        for (n, rows) in blocks.iter().enumerate() {
            used += self.height(rows) + if n == 0 { 0 } else { self.gap() };
            left_out |= cuts[n];
            let left = list.total - n - 1;
            let below = if left > 0 || list.more || left_out {
                self.footer(left, list.more, COMMAND_LINES)
            } else {
                Vec::new()
            };
            let separator = if below.is_empty() { 0 } else { SEPARATOR };
            if used + separator + self.height(&below) > room {
                break;
            }
            (fitting, footer) = (n + 1, below);
        }
        blocks.truncate(fitting);
        if fitting > 0 {
            return (blocks, footer);
        }
        let Some(first) = list.entries.first() else {
            return (blocks, footer);
        };
        // Less and less of the first one, until it goes. Its line and the carets stay.
        let mut shortest = (Vec::new(), Vec::new());
        for (head, help, command_lines) in [
            (HEAD_LINES, 0, COMMAND_LINES),
            (3, 0, COMMAND_LINES),
            (2, 0, 1),
            (1, 0, 1),
        ] {
            let (rows, _) = self.entry(first, Limits { head, help });
            let below = self.footer(list.total - 1, list.more, command_lines);
            let height = self.height(&rows) + SEPARATOR + self.height(&below);
            shortest = (rows, below);
            if height <= room {
                break;
            }
        }
        (vec![shortest.0], shortest.1)
    }
}

/// Lays the mistakes of `list` out for an output of `scale` 120ths, to take no more than `room`.
/// `command` shows all of them.
pub fn view(
    looks: Looks<'_>,
    words: &Words,
    command: &str,
    list: &List,
    room: (i32, i32),
    scale: u32,
    fonts: &mut Text,
) -> View {
    let menu = looks.menu;
    let border = menu.background.map_or(0, |b| b.border_width as i32);
    let [x, y] = Background::popup_padding(menu.background, menu.padding, i32::MAX);
    let (left, top) = (border + x + INSET, border + y + INSET);
    let font = Font {
        family: FAMILY.to_owned(),
        size: menu.font.size,
    };
    let metrics = fonts.line_metrics(&font);
    let columns = fonts.advance(&"0".repeat(COLUMNS), &font, scale);
    let command = shortened(&config::clean(command), MAX_COMMAND);
    let mut layout = Layout {
        looks,
        words,
        command: &command,
        font,
        metrics,
        scale,
        width: columns.min(room.0 - 2 * left).max(1),
        fonts,
        hints: Default::default(),
    };
    let (blocks, footer) = layout.fit(list, room.1 - 2 * top);
    let shown = blocks.len();

    // The background comes first; its size is set at the end.
    let mut scene = Vec::new();
    if let Some(background) = menu.background {
        scene.push(Op::Box {
            rect: Rect::default(),
            paint: background.normal,
            border_width: background.border_width,
            radius: background.radius,
        });
    }
    // As wide as what is in it.
    let mut wide = 1;
    for piece in blocks.iter().flatten().chain(&footer).flatten() {
        wide = wide.max(match piece {
            Piece::Text { x, text, .. } => x + layout.advance(text),
            Piece::Carets { x, to, .. } => {
                let to = i64::from(*to) * i64::from(UNSCALED) / i64::from(scale.max(1));
                x + to as i32 + layout.advance("^")
            }
        });
    }
    let wide = wide.min(layout.width);
    let mut at = top;
    let height = layout.metrics.height;
    let push = |scene: &mut Scene, rows: Vec<Row>, at: &mut i32| {
        for row in rows {
            for piece in row {
                let x = match piece {
                    Piece::Text { x, .. } | Piece::Carets { x, .. } => x,
                };
                let rect = Rect {
                    x: left + x,
                    y: *at,
                    width: (wide - x).max(0),
                    height,
                };
                let (font, baseline) = (layout.font.clone(), layout.metrics.ascent);
                scene.push(match piece {
                    Piece::Text { text, color, .. } => Op::Text {
                        rect,
                        text,
                        font,
                        color,
                        align: Align::Left,
                        baseline,
                    },
                    Piece::Carets { from, to, .. } => Op::Carets {
                        rect,
                        from,
                        to,
                        font,
                        color: looks.alert,
                        baseline,
                    },
                });
            }
            *at += height;
        }
    };
    let gap = layout.metrics.height / 2;
    for (n, rows) in blocks.into_iter().enumerate() {
        at += if n == 0 { 0 } else { gap };
        push(&mut scene, rows, &mut at);
    }
    if !footer.is_empty() {
        let color = menu.disabled_color;
        scene.push(Op::Box {
            rect: Rect {
                x: border + x,
                y: at + SEPARATOR / 2,
                width: wide + 2 * INSET,
                height: 1,
            },
            paint: Paint {
                fill: color,
                border: color,
            },
            border_width: 0,
            radius: 0,
        });
        at += SEPARATOR;
        push(&mut scene, footer, &mut at);
    }
    let size = (wide + 2 * left, at + top);
    if menu.background.is_some()
        && let Some(Op::Box { rect, .. }) = scene.first_mut()
    {
        *rect = Rect {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        };
    }
    View {
        scene,
        size,
        shown,
        left: list.total - shown,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::config::{Config, Finding, Help, Source};

    const COMMAND: &str = "specbar --check -c config.toml";

    /// A mistake at `what` in `line`, the only line of its file.
    fn finding(path: &str, line: &str, what: &str) -> Finding {
        let at = line.find(what).unwrap();
        Finding {
            source: Some(Rc::new(Source {
                path: Some(path.into()),
                text: line.to_owned(),
            })),
            span: Some(at..at + what.len()),
            key: "panel.size".to_owned(),
            what: "expected a whole number, not a string".to_owned(),
            help: Some(Help::Meant("size".to_owned())),
        }
    }

    fn report(mistakes: usize) -> Report {
        let one = finding("config.toml", "size = \"wide\"", "\"wide\"");
        Report {
            mistakes: (0..mistakes).map(|_| one.clone()).collect(),
            ..Report::default()
        }
    }

    thread_local! {
        /// Reading the fonts anew for every view would take most of the time.
        static FONTS: RefCell<Text> = RefCell::default();
    }

    fn lay(report: &Report, command: &str, code: &str, room: (i32, i32), scale: u32) -> View {
        let config = Config::default();
        let looks = Looks {
            menu: &config.menu,
            alert: config.alert_color,
        };
        let words = Words::choose(code, |_| None);
        let list = List::new(report);
        FONTS.with_borrow_mut(|fonts| view(looks, &words, command, &list, room, scale, fonts))
    }

    fn of(report: &Report, room: (i32, i32)) -> View {
        lay(report, COMMAND, "en", room, UNSCALED)
    }

    /// Each row of the view, its parts from left to right.
    fn rows(view: &View) -> Vec<String> {
        let mut texts: Vec<(i32, i32, &str)> = view
            .scene
            .iter()
            .filter_map(|op| match op {
                Op::Text { rect, text, .. } => Some((rect.y, rect.x, text.as_str())),
                _ => None,
            })
            .collect();
        texts.sort_unstable();
        texts
            .chunk_by(|a, b| a.0 == b.0)
            .map(|row| row.iter().map(|part| part.2).collect())
            .collect()
    }

    /// The mistakes that are drawn, by the first line of each.
    fn drawn(view: &View) -> usize {
        rows(view).iter().filter(|r| r.contains("error:")).count()
    }

    #[test]
    fn what_is_not_shown_is_counted() {
        for total in [1, 2, 19, 20, 21, 101, 1000] {
            for height in [60, 100, 130, 200, 331, 480, 800, 1600, 20_000] {
                let view = of(&report(total), (900, height));
                let at = format!("{total} in {height}");
                assert_eq!(view.shown + view.left, total, "{at}");
                assert!(view.shown >= 1, "{at}");
                assert_eq!(drawn(&view), view.shown, "{at}");
                assert!(view.shown <= KEPT, "{at}");
                // Below 130 there is no room for one mistake and the count.
                assert!(
                    height < 130 || view.size.1 <= height,
                    "{at}: {:?}",
                    view.size
                );
                let rows = rows(&view).join("\n");
                let counted = match view.left {
                    0 => None,
                    1 => Some("and 1 more mistake\n".to_owned()),
                    n => Some(format!("and {n} more mistakes\n")),
                };
                match counted {
                    Some(counted) => assert!(rows.contains(&counted), "{at}: {rows}"),
                    None => assert!(!rows.contains("more mistake"), "{at}: {rows}"),
                }
                // With all of them in full there is nothing to look up.
                if view.left > 0 {
                    assert!(rows.contains(COMMAND), "{at}: {rows}");
                } else if rows.contains("did you mean") {
                    assert!(!rows.contains(COMMAND), "{at}: {rows}");
                }
            }
        }
    }

    #[test]
    fn as_many_as_fit_are_shown() {
        // Each of the four rows, and half a row between two.
        let tall = of(&report(30), (900, 20_000)).size.1;
        let one = of(&report(1), (900, 20_000)).size.1;
        assert!(tall > 25 * one, "{tall} {one}");
        let few = of(&report(30), (900, 480));
        let more = of(&report(30), (900, 800));
        assert!(few.shown > 2 && more.shown > few.shown);
        // Another mistake would not have gone in.
        assert!(few.size.1 + one > 480, "{:?}", few.size);
        // All that fit are shown without a footer, although one with it would not.
        let two = of(&report(2), (900, 20_000));
        assert_eq!(of(&report(2), (900, two.size.1)), two);
    }

    #[test]
    fn more_than_were_looked_for_are_at_least_one() {
        let mut many = report(600);
        many.more = true;
        let view = of(&many, (900, 480));
        let least = format!("and at least {} more mistakes", view.left);
        assert!(rows(&view).contains(&least), "{:?}", rows(&view));
        // All that were found fit, and there are more.
        let mut two = report(2);
        two.more = true;
        let view = of(&two, (900, 800));
        assert_eq!((view.shown, view.left), (2, 0));
        let least = "and at least 1 more mistake".to_owned();
        assert!(rows(&view).contains(&least), "{:?}", rows(&view));
    }

    #[test]
    fn each_mistake_says_what_check_says() {
        let report = Report {
            mistakes: vec![finding("config.toml", "\tsize\t= \"wide\"", "\"wide\"")],
            warnings: report(1).mistakes,
            ..Report::default()
        };
        let view = of(&report, (900, 800));
        let written = report.render(crate::config::Paint(false));
        // Without the carets, which are drawn, and the warnings.
        let written: Vec<&str> = written
            .lines()
            .take_while(|l| !l.contains("warning:"))
            .filter(|l| !l.contains('^'))
            .collect();
        let shown = rows(&view);
        let shown: Vec<&str> = shown
            .iter()
            .map(String::as_str)
            .filter(|r| !r.ends_with(" | "))
            .collect();
        // The help's mark is a part of its own, a space apart there.
        assert_eq!(shown, written);
    }

    /// The line of the only mistake as drawn, and where in it the carets begin and end, both as
    /// they are and as the line's own width says of what is `marked` in it.
    fn marked(line: &str, what: &str, room: i32, scale: u32) -> (String, (i32, i32), (i32, i32)) {
        let report = Report {
            mistakes: vec![finding("c.toml", line, what)],
            ..Report::default()
        };
        let view = lay(&report, COMMAND, "en", (room, 800), scale);
        let carets: Vec<(Rect, i32, i32)> = view
            .scene
            .iter()
            .filter_map(|op| match op {
                Op::Carets { rect, from, to, .. } => Some((*rect, *from, *to)),
                _ => None,
            })
            .collect();
        let [(rect, from, to)] = carets[..] else {
            panic!("{carets:?}");
        };
        let (text, font) = view
            .scene
            .iter()
            .find_map(|op| match op {
                Op::Text {
                    rect: r,
                    text,
                    font,
                    ..
                } if r.x == rect.x && r.y < rect.y => Some((text.clone(), font.clone())),
                _ => None,
            })
            .expect("the line above the carets");
        // As the painter measures: the advance of what comes before, and with what is marked.
        let mut fonts = Text::default();
        let size = pixels(font.size) * scale as f32 / UNSCALED as f32;
        let shown = what.replace('\t', " ");
        let start = text
            .find(shown.trim_end())
            .expect("what is wrong in the line");
        let end = start + shown.trim_end().len();
        let before = fonts.glyphs(&text[..start], &font, size, |_| {});
        let through = fonts.glyphs(&text[..end], &font, size, |_| {});
        (text, (from, to), (before, through))
    }

    #[test]
    fn the_carets_are_under_what_is_wrong() {
        for line in [
            "a = WRONG",
            "\ta\t= WRONG",
            "\"日本語のキー\" = WRONG",
            "\"e\u{301}e\u{301}e\u{301}\" = WRONG",
            "\"🎉🎉 👨\u{200d}👩\u{200d}👧\" = WRONG",
            "\"ｗｉｄｅ\" = WRONG",
        ] {
            for scale in [UNSCALED, 150, 180, 240] {
                let (text, carets, wanted) = marked(line, "WRONG", 900, scale);
                assert_eq!(carets, wanted, "{line} at {scale}: {text}");
            }
        }
        // What is wrong is itself of such characters.
        for what in ["\"日本語\"", "\"e\u{301}x\"", "\"🎉a🎉\""] {
            let line = format!("key = {what} # after");
            let (text, carets, wanted) = marked(&line, what, 900, 150);
            assert_eq!(carets, wanted, "{what}: {text}");
        }
    }

    #[test]
    fn a_long_line_is_cut_and_the_mark_stays() {
        for fill in ["a", "日", "🎉", "e\u{301}"] {
            let line = format!("{}WRONG{}", fill.repeat(200), fill.repeat(200));
            for room in [300, 480, 900, 1600] {
                let (text, carets, wanted) = marked(&line, "WRONG", room, 150);
                assert!(
                    text.starts_with('…') && text.ends_with('…'),
                    "{fill} {room}: {text}"
                );
                assert_eq!(carets, wanted, "{fill} {room}: {text}");
            }
        }
        // More is wrong than there is room for: the start of it is marked.
        let line = format!("a = \"{}\"", "x".repeat(300));
        let report = Report {
            mistakes: vec![finding("c.toml", &line, &line[4..])],
            ..Report::default()
        };
        let view = of(&report, (400, 800));
        assert!(
            rows(&view)
                .iter()
                .any(|r| r.contains("a = \"x") && r.ends_with('…'))
        );
        assert!(view.size.0 <= 400);
        // What is beyond the end of a line that is cut has its caret.
        let line = "y".repeat(300);
        let mut beyond = finding("c.toml", &line, "y");
        beyond.span = Some(300..300);
        let report = Report {
            mistakes: vec![beyond],
            ..Report::default()
        };
        let view = of(&report, (400, 800));
        let caret = view.scene.iter().find_map(|op| match op {
            Op::Carets { rect, to, .. } => Some((rect.width, *to)),
            _ => None,
        });
        let (width, to) = caret.expect("carets");
        assert!(to <= width, "{to} {width}");
    }

    #[test]
    fn everything_stays_inside_the_window_and_the_output() {
        let path = format!("/{}/config.toml", "directory-of-a-long-name/".repeat(160));
        let command = format!("specbar --check -c {path}");
        let mut long = finding(&path, &format!("key = {}", "z ".repeat(1 << 16)), "key");
        long.key = "k".repeat(400);
        long.what = "a long word ".repeat(100);
        long.help = Some(Help::Expected(vec!["a name".to_owned(); 200]));
        // Every language at the narrowest and on a small output, and more sizes in one.
        let mut cases = Vec::new();
        for (code, _) in crate::i18n::FILES {
            cases.push((*code, 30, (300, 480), UNSCALED));
            cases.push((*code, 30, (758, 480), 150));
        }
        for room in [(800, 438), (3000, 2000)] {
            cases.push(("en", 1, room, UNSCALED));
            cases.push(("en", 30, room, 240));
        }
        for (code, total, room, scale) in cases {
            let report = Report {
                mistakes: vec![long.clone(); total],
                ..Report::default()
            };
            let view = lay(&report, &command, code, room, scale);
            let at = format!("{code} {total} {room:?} {scale}: {:?}", view.size);
            assert!(view.size.0 <= room.0 && view.size.1 <= room.1, "{at}");
            assert_eq!(view.shown + view.left, total, "{at}");
            for op in &view.scene {
                let Op::Text {
                    rect, text, font, ..
                } = op
                else {
                    continue;
                };
                assert!(rect.x + rect.width <= view.size.0, "{at}: {op:?}");
                assert!(rect.y + rect.height <= view.size.1, "{at}: {op:?}");
                let wide = FONTS.with_borrow_mut(|fonts| fonts.advance(text, font, scale));
                assert!(wide <= rect.width, "{at}: {wide} {op:?}");
            }
            // The start of the command and the name of the file at its end.
            let rows = rows(&view).concat().replace(' ', "");
            assert!(rows.contains("specbar--check-c/"), "{at}: {rows}");
            assert!(rows.ends_with("config.toml"), "{at}: {rows}");
            assert!(view.scene.iter().any(|op| matches!(op, Op::Carets { .. })));
        }
    }

    #[test]
    fn a_first_mistake_that_is_too_tall_is_shortened() {
        let mut tall = finding("config.toml", "size = \"wide\"", "\"wide\"");
        tall.what = "word ".repeat(30);
        tall.help = Some(Help::Expected(vec!["a name".to_owned(); 20]));
        let report = Report {
            mistakes: vec![tall],
            ..Report::default()
        };
        let whole = of(&report, (400, 2000));
        assert!(!rows(&whole).concat().contains(COMMAND));
        let short = of(&report, (400, 150));
        assert_eq!((short.shown, short.left), (1, 0));
        assert!(short.size.1 <= 150, "{:?}", short.size);
        let rows = rows(&short).join("\n");
        assert!(rows.contains("size = \"wide\""), "{rows}");
        assert!(rows.contains('…') && rows.contains(COMMAND), "{rows}");
        assert!(!rows.contains("more mistake"), "{rows}");
    }

    #[test]
    fn the_kind_keeps_its_colour_in_a_line_that_is_cut() {
        let view = of(&report(5), (300, 60));
        assert!(rows(&view)[0].ends_with('…'), "{:?}", rows(&view));
        let alert = Config::default().alert_color;
        let coloured = |op: &Op| matches!(op, Op::Text { text, color, .. } if text == "error:" && *color == alert);
        assert!(view.scene.iter().any(coloured), "{:?}", rows(&view));
    }

    #[test]
    fn what_is_kept_of_a_report_is_bounded() {
        let zalgo = format!("a{}WRONG{0}", "\u{301}".repeat(1 << 18));
        let mistakes = vec![finding("c.toml", &zalgo, "WRONG"); 3];
        let mut report = Report {
            mistakes,
            ..Report::default()
        };
        let one = report.mistakes[0].clone();
        report.mistakes.extend(std::iter::repeat_n(one, 500));
        let list = List::new(&report);
        assert_eq!((list.entries.len(), list.total), (KEPT, 503));
        let code = list.entries[0].code.as_ref().unwrap();
        assert!(code.line.chars().count() <= MAX_LINE + 2);
        assert_eq!(&code.line[code.marked.clone()], "WRONG");
        assert_eq!(shortened("abcdefghij", 7), "ab…ghij");
    }

    #[test]
    fn nothing_that_could_steer_text_is_drawn() {
        let mut bad = finding("a\u{202e}\u{1b}.toml", "k = \"\u{1b}[31m\u{202e}x\"", "x");
        bad.key = "k\u{2066}".to_owned();
        bad.what = "w\r\n\u{9b}".to_owned();
        bad.help = Some(Help::Meant("\u{202e}".to_owned()));
        let report = Report {
            mistakes: vec![bad; 40],
            ..Report::default()
        };
        let view = lay(
            &report,
            "specbar --check -c a\u{202e}\u{1b}.toml",
            "en",
            (900, 480),
            UNSCALED,
        );
        for row in rows(&view) {
            assert_eq!(config::clean(&row), row);
        }
    }
}
