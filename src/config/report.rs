//! What is wrong with a configuration, and how it is said: one kind of finding for the file, the
//! theme file and the translations of scripts, and one way of writing it.

use std::fmt::{self, Write as _};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;

/// More mistakes than this are counted, not shown; the same for warnings.
const SHOWN: usize = 20;
/// Columns of the line of a mistake, and how many of them come before the mark in a long one.
const WIDTH: usize = 96;
const BEFORE: usize = 32;
/// Of the lines in words.
const MAX_WORDS: usize = 400;

/// A file that findings are about.
#[derive(Debug, PartialEq, Eq)]
pub struct Source {
    /// `None` for a text without a file.
    pub path: Option<PathBuf>,
    pub text: String,
}

/// What helps to put a mistake right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Help {
    /// The name that was probably meant.
    Meant(String),
    /// A key that this table does not have, and that table has.
    KeyOf(String),
    /// What could be there, where no name is near.
    Expected(Vec<String>),
}

/// The line of a finding as it is shown, with what is wrong in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    /// Of the line, from 1.
    pub number: usize,
    /// Safe to print, and cut around the mark if it is long.
    pub line: String,
    /// What to mark, in the columns of a terminal.
    pub columns: Range<usize>,
    /// The same in the bytes of `line`; empty for a mark beyond its end.
    pub marked: Range<usize>,
}

/// One mistake or warning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// `None` for one about no file.
    pub source: Option<Rc<Source>>,
    /// Where in the file's text; `None` for one about the file as a whole.
    pub span: Option<Range<usize>>,
    /// Empty if no key is at fault.
    pub key: String,
    pub what: String,
    pub help: Option<Help>,
}

impl Finding {
    /// Line and column of where it starts, from 1; the column counts characters.
    pub fn position(&self) -> Option<(usize, usize)> {
        let (source, span) = (self.source.as_ref()?, self.span.as_ref()?);
        let (line, start) = line_of(&source.text, span.start);
        let column = source.text[start..floor(&source.text, span.start)]
            .chars()
            .count();
        Some((line, column + 1))
    }

    /// The file and the place in it, as far as there are any: `FILE:LINE:COLUMN:`, safe to
    /// print.
    pub fn at(&self) -> String {
        let mut at = String::new();
        let path = self.source.as_ref().and_then(|s| s.path.as_ref());
        if let Some(path) = path {
            let _ = write!(at, "{}:", path.display());
        }
        if let Some((line, column)) = self.position() {
            if path.is_none() {
                let _ = write!(at, "line {line}:{column}:");
            } else {
                let _ = write!(at, "{line}:{column}:");
            }
        }
        clean(&at)
    }

    /// The key and what is wrong, safe to print and bounded.
    pub fn words(&self) -> String {
        let mut words = String::new();
        if !self.key.is_empty() {
            let _ = write!(words, "{}: ", self.key);
        }
        words.push_str(&self.what);
        bounded(&clean(&words), MAX_WORDS)
    }

    /// The line with what is wrong, for a finding that has a place in a text.
    pub fn code(&self) -> Option<Code> {
        let (source, span) = (self.source.as_ref()?, self.span.as_ref()?);
        let (number, _) = self.position()?;
        let (line, columns, marked) = excerpt(&source.text, span);
        Some(Code {
            number,
            line,
            columns,
            marked,
        })
    }

    /// What would help, in words that are safe to print.
    pub fn hint(&self) -> Option<String> {
        let help = match self.help.as_ref()? {
            Help::Meant(name) => format!("did you mean {name:?}?"),
            Help::KeyOf(table) => format!("it is a key of {table}"),
            Help::Expected(names) => format!("expected one of {}", names.join(", ")),
        };
        Some(clean(&help))
    }

    /// The file and the place in it, the key and what is wrong, in one line.
    fn headline(&self, warning: bool, paint: Paint) -> String {
        let at = self.at();
        let kind = if warning {
            paint.wrap("1;33", "warning:")
        } else {
            paint.wrap("1;31", "error:")
        };
        let words = self.words();
        if at.is_empty() {
            format!("{kind} {words}")
        } else {
            format!("{} {kind} {words}", paint.wrap("1", &at))
        }
    }

    fn write(&self, out: &mut String, warning: bool, paint: Paint) {
        out.push_str(&self.headline(warning, paint));
        out.push('\n');
        if let Some(code) = self.code() {
            let number = code.number.to_string();
            let gutter = " ".repeat(number.len());
            let colour = if warning { "1;33" } else { "1;31" };
            let _ = writeln!(out, "  {number} | {}", code.line);
            let marks = paint.wrap(colour, &"^".repeat(code.columns.len()));
            let _ = writeln!(
                out,
                "  {gutter} | {}{marks}",
                " ".repeat(code.columns.start)
            );
        }
        if let Some(help) = self.hint() {
            // Long lists are wrapped.
            let mut line = "   =".to_owned();
            for word in help.split(' ') {
                if line.chars().count() + word.chars().count() >= WIDTH {
                    out.push_str(&line);
                    out.push('\n');
                    line = "    ".to_owned();
                }
                line.push(' ');
                line.push_str(word);
            }
            out.push_str(&bounded(&line, 4 * WIDTH));
            out.push('\n');
        }
    }
}

/// Whether to colour.
#[derive(Clone, Copy, Debug, Default)]
pub struct Paint(pub bool);

impl Paint {
    /// For standard error: colours on a terminal that is not `dumb`, and none with `NO_COLOR`.
    pub fn for_stderr() -> Self {
        use std::io::IsTerminal as _;
        Self::choose(
            std::io::stderr().is_terminal(),
            std::env::var_os("NO_COLOR").as_deref(),
            std::env::var_os("TERM").as_deref(),
        )
    }

    fn choose(
        terminal: bool,
        no_color: Option<&std::ffi::OsStr>,
        term: Option<&std::ffi::OsStr>,
    ) -> Self {
        Self(
            terminal
                && no_color.is_none_or(|value| value.is_empty())
                && term.is_none_or(|term| term != "dumb"),
        )
    }

    fn wrap(self, code: &str, text: &str) -> String {
        if self.0 {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }
}

/// Everything found in a configuration.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// In the order of the lines, the configuration file before a theme file.
    pub mistakes: Vec<Finding>,
    pub warnings: Vec<Finding>,
    /// There are more mistakes than were looked for.
    pub more: bool,
}

impl Report {
    /// Sorts by file and position, and takes out what is there twice.
    pub(crate) fn order(findings: &mut Vec<Finding>) {
        findings.sort_by_cached_key(|f| {
            let source = f.source.as_ref();
            let path = source.and_then(|s| s.path.clone());
            // The configuration file has no `themes` in its name and comes first.
            let theme = path
                .as_deref()
                .and_then(|p| p.parent()?.file_name())
                .is_some_and(|d| !d.is_empty() && (d == "themes" || d == "translations"));
            let start = f.span.as_ref().map(|s| s.start);
            (theme, path, start, f.key.clone(), f.what.clone())
        });
        findings.dedup();
    }

    /// The mistakes and then the warnings, each with its line, and how many more there are.
    pub fn render(&self, paint: Paint) -> String {
        let mut out = String::new();
        for (list, warning) in [(&self.mistakes, false), (&self.warnings, true)] {
            for finding in list.iter().take(SHOWN) {
                finding.write(&mut out, warning, paint);
            }
            let left = list.len().saturating_sub(SHOWN);
            let more = !warning && self.more;
            if left > 0 || more {
                let kind = if warning { "warnings" } else { "mistakes" };
                let least = if more { "at least " } else { "" };
                let _ = writeln!(out, "and {least}{left} more {kind}");
            }
        }
        out
    }

    /// `"2 mistakes and 1 warning"`; empty without either.
    pub fn count(&self) -> String {
        let counted = |n: usize, what: &str| match n {
            0 => None,
            1 => Some(format!("1 {what}")),
            n => Some(format!("{n} {what}s")),
        };
        let mistakes = counted(self.mistakes.len(), "mistake").map(|m| {
            let least = if self.more { "at least " } else { "" };
            format!("{least}{m}")
        });
        let parts = [mistakes, counted(self.warnings.len(), "warning")];
        parts
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" and ")
    }

    /// The first mistake in one line, with the file's name only: for the sign on the bar.
    pub fn first(&self) -> Option<String> {
        let first = self.mistakes.first()?;
        let mut short = first.clone();
        short.source = first.source.as_ref().map(|source| {
            let name = source.path.as_ref().and_then(|p| p.file_name());
            Rc::new(Source {
                path: name.map(PathBuf::from),
                text: source.text.clone(),
            })
        });
        let line = short.headline(false, Paint(false));
        Some(line.replacen("error: ", "", 1))
    }
}

/// The mistakes without colours, one below the other.
impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.render(Paint(false)).trim_end())
    }
}

/// The last character boundary at or before `at`.
fn floor(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// The number of the line of the byte `at`, from 1, and where it starts.
fn line_of(text: &str, at: usize) -> (usize, usize) {
    let before = &text.as_bytes()[..floor(text, at)];
    let line = 1 + before.iter().filter(|&&b| b == b'\n').count();
    let start = before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |n| n + 1);
    (line, start)
}

/// Whether a character must not reach a terminal as it is: controls, and those that change the
/// direction of what follows.
fn unsafe_for_terminal(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{061c}')
}

/// `text` as one line that is safe to print.
pub fn clean(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\t' | '\n' => ' ',
            c if unsafe_for_terminal(c) => '\u{fffd}',
            c => c,
        })
        .collect()
}

fn bounded(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

/// The columns that a character takes on a terminal: an approximation of Unicode's East Asian
/// Width and of its combining marks, without a table of all of it.
fn columns(c: char) -> usize {
    match u32::from(c) {
        0x300..=0x36f
        | 0x483..=0x489
        | 0x591..=0x5bd
        | 0x610..=0x61a
        | 0x64b..=0x65f
        | 0x900..=0x902
        | 0x93c
        | 0x941..=0x948
        | 0x94d
        | 0xe31
        | 0xe34..=0xe3a
        | 0xe47..=0xe4e
        | 0x1ab0..=0x1aff
        | 0x1dc0..=0x1dff
        | 0x200b..=0x200d
        | 0x20d0..=0x20ff
        | 0x302a..=0x302f
        | 0x3099..=0x309a
        | 0xfe00..=0xfe0f
        | 0xfe20..=0xfe2f
        | 0x1f3fb..=0x1f3ff
        | 0xe0000..=0xe01ef => 0,
        0x1100..=0x115f
        | 0x231a..=0x231b
        | 0x23e9..=0x23ec
        | 0x25fd..=0x25fe
        | 0x2614..=0x2615
        | 0x2648..=0x2653
        | 0x26aa..=0x26ab
        | 0x2705
        | 0x2728
        | 0x274c
        | 0x2753..=0x2755
        | 0x2b50
        | 0x2e80..=0x3029
        | 0x3030..=0x303e
        | 0x3041..=0x3098
        | 0x309b..=0x33ff
        | 0x3400..=0x4dbf
        | 0x4e00..=0x9fff
        | 0xa000..=0xa4cf
        | 0xac00..=0xd7a3
        | 0xf900..=0xfaff
        | 0xfe30..=0xfe4f
        | 0xff00..=0xff60
        | 0xffe0..=0xffe6
        | 0x1f300..=0x1f64f
        | 0x1f680..=0x1f6ff
        | 0x1f900..=0x1f9ff
        | 0x20000..=0x3fffd => 2,
        _ => 1,
    }
}

/// The line of `span` as it is shown, the columns of it to mark and the bytes of them. Tabs are
/// spaces, what a terminal must not get is replaced, and a long line is cut around the mark.
fn excerpt(text: &str, span: &Range<usize>) -> (String, Range<usize>, Range<usize>) {
    let (_, start) = line_of(text, span.start);
    let rest = &text[start..];
    let line = rest.split('\n').next().unwrap_or(rest);
    let line = line.strip_suffix('\r').unwrap_or(line);
    let from = floor(text, span.start) - start;
    let to = floor(text, span.end).saturating_sub(start).max(from);
    // Each character as shown, its column and width, and whether it is marked.
    let mut cells: Vec<(char, usize, usize, bool)> = Vec::new();
    let mut column = 0;
    let mut mark: Option<Range<usize>> = None;
    // When to let go of what is too far before the mark to be shown: a line can be a megabyte.
    let mut most = 4 * WIDTH;
    for (at, c) in line.char_indices() {
        if mark.is_none() && column > WIDTH && cells.len() >= most {
            cells.retain(|cell| cell.1 + BEFORE >= column);
            most = (2 * cells.len()).max(4 * WIDTH);
        }
        let (c, width) = match c {
            '\t' => (' ', 4 - column % 4),
            c if unsafe_for_terminal(c) => ('\u{fffd}', 1),
            c => (c, columns(c)),
        };
        let marked = (at >= from && at < to) || at == from;
        if marked {
            let range = mark.get_or_insert(column..column);
            range.end = column + width;
        }
        cells.push((c, column, width, marked));
        column += width;
        // No more than can be shown after the start of the mark.
        if mark.as_ref().is_some_and(|m| column > m.start + WIDTH) {
            break;
        }
    }
    // A mark beyond the end of the line, or of nothing, is one column.
    let mut mark = mark.unwrap_or(column..column + 1);
    mark.end = mark.end.max(mark.start + 1);
    let first = if column <= WIDTH {
        0
    } else {
        mark.start.saturating_sub(BEFORE)
    };
    let mut shown = String::new();
    let mut begun = None;
    let mut end = first;
    let mut bytes: Option<Range<usize>> = None;
    for (c, at, width, marked) in &cells {
        if *at < first {
            continue;
        }
        if at + width > first + WIDTH {
            shown.push('…');
            break;
        }
        begun.get_or_insert(*at);
        let before = shown.len();
        if *c == ' ' {
            shown.extend(std::iter::repeat_n(' ', *width));
        } else {
            shown.push(*c);
        }
        if *marked {
            bytes.get_or_insert(before..before).end = shown.len();
        }
        end = at + width;
    }
    let begun = begun.unwrap_or(first);
    let cut = usize::from(first > 0);
    let mut bytes = bytes.unwrap_or(shown.len()..shown.len());
    if cut > 0 {
        shown.insert(0, '…');
        bytes.start += '…'.len_utf8();
        bytes.end += '…'.len_utf8();
    }
    let offset = |column: usize| column.saturating_sub(begun) + cut;
    let start = offset(mark.start);
    let stop = offset(mark.end.min(end.max(mark.start + 1))).max(start + 1);
    (shown, start..stop, bytes)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    /// The excerpt of the first `what` in `text`.
    fn of(text: &str, what: &str) -> (String, Range<usize>) {
        let at = text.find(what).unwrap();
        columns_of(text, &(at..at + what.len()))
    }

    fn columns_of(text: &str, span: &Range<usize>) -> (String, Range<usize>) {
        let (shown, columns, _) = excerpt(text, span);
        (shown, columns)
    }

    #[test]
    fn the_marked_bytes_are_those_of_what_is_wrong() {
        let marked = |text: &str, what: &str| {
            let at = text.find(what).unwrap();
            let (shown, _, bytes) = excerpt(text, &(at..at + what.len()));
            shown[bytes].to_owned()
        };
        assert_eq!(marked("\ta\t= xy", "xy"), "xy");
        assert_eq!(marked("\"日本\" = x", "x"), "x");
        assert_eq!(marked("a = \"日本\"", "日本"), "日本");
        assert_eq!(marked("e\u{301} = \u{301}x", "\u{301}x"), "\u{301}x");
        assert_eq!(marked("a\tb", "\t"), "   ");
        let long = format!("{}XY{}", "a".repeat(500), "b".repeat(500));
        assert_eq!(marked(&long, "XY"), "XY");
        // Beyond the end there is nothing to take.
        let (shown, _, bytes) = excerpt("a =", &(3..3));
        assert_eq!(bytes, shown.len()..shown.len());
    }

    #[test]
    fn the_mark_is_under_what_is_wrong() {
        let shown = |s: &str, mark| (s.to_owned(), mark);
        assert_eq!(of("a = 1\nb = \"x\"\n", "\"x\""), shown("b = \"x\"", 4..7));
        // Tabs count to the next fourth column.
        assert_eq!(of("\ta\t= xy", "xy"), shown("    a   = xy", 10..12));
        // Wide and combining characters.
        assert_eq!(of("\"日本\" = x", "x"), shown("\"日本\" = x", 9..10));
        assert_eq!(of("e\u{301} = x", "x"), shown("e\u{301} = x", 4..5));
        assert_eq!(of("a = \"日本\"", "日本"), shown("a = \"日本\"", 5..9));
        // CRLF leaves no carriage return.
        assert_eq!(of("a = x\r\nb = 1\r\n", "x"), shown("a = x", 4..5));
        // A span beyond its line is marked to the line's end.
        assert_eq!(columns_of("a = [\n1]", &(4..8)), shown("a = [", 4..5));
        assert_eq!(columns_of("", &(0..0)), shown("", 0..1));
        assert_eq!(columns_of("a =", &(3..3)), shown("a =", 3..4));
        assert_eq!(columns_of("é", &(1..2)), shown("é", 0..1));
    }

    #[test]
    fn a_long_line_is_cut_around_the_mark() {
        let text = format!("{}XY{}", "a".repeat(500), "b".repeat(500));
        let (shown, mark) = of(&text, "XY");
        assert!(shown.starts_with('…') && shown.ends_with('…'), "{shown}");
        assert!(shown.chars().count() <= WIDTH + 2, "{shown}");
        let marked: String = shown.chars().skip(mark.start).take(mark.len()).collect();
        assert_eq!(marked, "XY");
        // A mark longer than the line that is shown.
        let text = format!("a = \"{}\"", "x".repeat(1000));
        let (shown, mark) = columns_of(&text, &(4..text.len()));
        assert_eq!(mark.start, 4);
        assert!(mark.end <= shown.chars().count(), "{mark:?} {shown}");
        // Of wide characters too.
        let text = format!("a = \"{}Z\"", "日".repeat(300));
        let (shown, mark) = of(&text, "Z");
        let mut column = 0;
        let marked = shown.chars().find(|c| {
            column += columns(*c);
            column > mark.start
        });
        assert_eq!(marked, Some('Z'), "{shown} {mark:?}");
    }

    #[test]
    fn what_comes_before_a_mark_far_along_is_that_much() {
        // Letting go of what is not shown changes nothing of what is.
        for length in [95, 96, 383, 384, 385, 10_000] {
            for fill in ["a", "日", "e\u{301}", "\t"] {
                let text = format!("{}XY", fill.repeat(length));
                let (shown, mark) = of(&text, "XY");
                assert!(shown.ends_with("XY"), "{fill} {length}: {shown}");
                let wide: usize = shown.chars().map(columns).sum();
                assert_eq!(mark, wide - 2..wide, "{fill} {length}: {shown}");
                assert!(wide <= WIDTH + 1, "{fill} {length}: {wide}");
                if wide > WIDTH / 2 && shown.starts_with('…') {
                    assert_eq!(mark.start, BEFORE + 1, "{fill} {length}: {shown}");
                }
            }
        }
    }

    #[test]
    fn nothing_reaches_the_terminal_that_could_steer_it() {
        let text = "a = \"\u{1b}[31m\u{7}\u{202e}\u{9b}\" x";
        let (shown, _) = of(text, "x");
        assert!(!shown.chars().any(unsafe_for_terminal), "{shown:?}");
        let report = Report {
            mistakes: vec![Finding {
                source: Some(Rc::new(Source {
                    path: Some("/a\u{1b}b".into()),
                    text: text.to_owned(),
                })),
                span: Some(0..1),
                key: "k\u{1b}".to_owned(),
                what: "w\r\n\u{202e}".to_owned(),
                help: Some(Help::Meant("\u{1b}".to_owned())),
            }],
            ..Report::default()
        };
        let out = report.render(Paint(false));
        assert!(
            !out.chars().any(|c| c != '\n' && unsafe_for_terminal(c)),
            "{out:?}"
        );
    }

    #[test]
    fn colours_only_on_a_terminal_that_wants_them() {
        let choose = |terminal, no_color: Option<&str>, term: Option<&str>| {
            Paint::choose(terminal, no_color.map(OsStr::new), term.map(OsStr::new)).0
        };
        assert!(choose(true, None, Some("xterm")));
        assert!(choose(true, Some(""), None));
        assert!(!choose(false, None, Some("xterm")));
        assert!(!choose(true, Some("1"), Some("xterm")));
        assert!(!choose(true, None, Some("dumb")));
    }

    #[test]
    fn only_so_many_are_shown() {
        let finding = |n: usize| Finding {
            source: None,
            span: None,
            key: String::new(),
            what: format!("number {n}"),
            help: None,
        };
        let report = Report {
            mistakes: (0..30).map(finding).collect(),
            warnings: vec![finding(0)],
            more: true,
        };
        let out = report.render(Paint(false));
        assert_eq!(out.lines().count(), SHOWN + 2);
        assert!(out.contains("and at least 10 more mistakes"), "{out}");
        assert_eq!(report.count(), "at least 30 mistakes and 1 warning");
    }
}
