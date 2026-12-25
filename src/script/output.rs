//! What a script says: plain text, or the JSON that waybar's custom modules print. Everything is
//! untrusted: bounded and cleaned here.

use serde_json::Value;

use super::panel::Panel;

/// Of the text shown on the bar.
const MAX_TEXT: usize = 256;
const MAX_TOOLTIP: usize = 4096;
/// Of an icon's name or path.
const MAX_ICON: usize = 1024;
/// Characters of a glyph, as in the configuration.
const MAX_GLYPH: usize = 8;
const MAX_CLASSES: usize = 8;
const MAX_CLASS: usize = 64;

/// One update of a script.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    /// Without control characters but the newline, and without markup.
    pub text: String,
    pub tooltip: Option<String>,
    /// A theme name or a path.
    pub icon: Option<String>,
    /// Characters that stand for a picture, chosen by the script.
    pub glyph: Option<String>,
    pub classes: Vec<String>,
    /// At most 100.
    pub percentage: Option<u32>,
    /// What a click opens.
    pub panel: Option<Panel>,
}

impl Output {
    /// What the whole output of one run says: a JSON object on its first line, or else lines of
    /// text, tooltip and class, as waybar reads them.
    pub fn of_run(data: &[u8]) -> Self {
        let text = String::from_utf8_lossy(data);
        let mut lines = text.lines().skip_while(|l| l.trim().is_empty());
        let first = lines.next().unwrap_or_default();
        if let Some(output) = Self::json(first) {
            return output;
        }
        Self {
            text: clean(first, MAX_TEXT),
            tooltip: lines
                .next()
                .map(|l| clean(l, MAX_TOOLTIP))
                .filter(|t| !t.is_empty()),
            classes: lines.next().into_iter().flat_map(class).collect(),
            ..Self::default()
        }
    }

    /// What one line of a script that keeps running says.
    pub fn of_line(line: &[u8]) -> Self {
        let line = String::from_utf8_lossy(line);
        Self::json(&line).unwrap_or_else(|| Self {
            text: clean(&line, MAX_TEXT),
            ..Self::default()
        })
    }

    fn json(line: &str) -> Option<Self> {
        let line = line.trim();
        if !line.starts_with('{') {
            return None;
        }
        let object: serde_json::Map<String, Value> = serde_json::from_str(line).ok()?;
        let string = |key: &str, max| match object.get(key)? {
            Value::String(s) => Some(clean(s, max)),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        };
        let classes = match object.get("class") {
            Some(Value::String(s)) => class(s).into_iter().collect(),
            Some(Value::Array(all)) => all
                .iter()
                .filter_map(Value::as_str)
                .filter_map(class)
                .take(MAX_CLASSES)
                .collect(),
            _ => Vec::new(),
        };
        let percentage = object
            .get("percentage")
            .and_then(Value::as_f64)
            .map(|p| p.clamp(0.0, 100.0).round() as u32);
        Some(Self {
            text: string("text", MAX_TEXT).unwrap_or_default(),
            tooltip: string("tooltip", MAX_TOOLTIP).filter(|t| !t.is_empty()),
            // Not cleaned: a path is what it is.
            icon: object
                .get("icon")
                .and_then(Value::as_str)
                .filter(|i| !i.is_empty() && i.len() <= MAX_ICON)
                .map(str::to_owned),
            glyph: object.get("glyph").and_then(Value::as_str).and_then(glyph),
            classes,
            percentage,
            panel: object.get("panel").and_then(Panel::parse),
        })
    }
}

/// `glyph` as characters that stand for a picture, if it can be.
pub(super) fn glyph(glyph: &str) -> Option<String> {
    let count = glyph.chars().count();
    let fits = (1..=MAX_GLYPH).contains(&count) && !glyph.chars().any(char::is_control);
    fits.then(|| glyph.to_owned())
}

pub(super) fn class(name: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty() && name.len() <= MAX_CLASS).then(|| name.to_owned())
}

/// The tags of Pango's markup, which scripts for waybar use.
const TAGS: [&str; 9] = ["b", "big", "i", "s", "small", "span", "sub", "sup", "u"];
const ENTITIES: [(&str, char); 5] = [
    ("&amp;", '&'),
    ("&lt;", '<'),
    ("&gt;", '>'),
    ("&quot;", '"'),
    ("&apos;", '\''),
];

/// The length of the Pango tag at the start of `text`, if there is one.
fn tag(text: &str) -> Option<usize> {
    let end = text.find('>')?;
    let inner = text.get(1..end)?;
    let name = inner.strip_prefix('/').unwrap_or(inner);
    let name = name.split(|c: char| c.is_ascii_whitespace()).next()?;
    TAGS.contains(&name).then_some(end + 1)
}

/// `text` without markup, terminal sequences and control characters but the newline, of at most
/// `max` characters.
pub fn clean(text: &str, max: usize) -> String {
    let mut kept = String::new();
    let mut count = 0;
    let mut rest = text;
    while count < max {
        let Some(mut c) = rest.chars().next() else {
            break;
        };
        let mut length = c.len_utf8();
        if c == '<'
            && let Some(tag) = tag(rest)
        {
            rest = &rest[tag..];
            continue;
        }
        if c == '&'
            && let Some((name, meant)) = ENTITIES.iter().find(|e| rest.starts_with(e.0))
        {
            (c, length) = (*meant, name.len());
        }
        // A colour sequence of a terminal: up to its final letter.
        if c == '\u{1b}' {
            let end = rest.find(|c: char| c.is_ascii_alphabetic());
            rest = &rest[end.map_or(rest.len(), |end| end + 1)..];
            continue;
        }
        rest = &rest[length..];
        let c = match c {
            '\t' => ' ',
            // Which reorder text.
            '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' => continue,
            '\u{2066}'..='\u{2069}' => continue,
            '\n' => '\n',
            c if c.is_control() => continue,
            c => c,
        };
        kept.push(c);
        count += 1;
    }
    kept.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_output_is_text_tooltip_and_class() {
        let output = Output::of_run(b"\n42 %\nbusy\nwarning\nrest\n");
        assert_eq!(output.text, "42 %");
        assert_eq!(output.tooltip.as_deref(), Some("busy"));
        assert_eq!(output.classes, ["warning"]);
        assert_eq!(Output::of_run(b""), Output::default());
        assert_eq!(Output::of_line(b"a\r").text, "a");
    }

    #[test]
    fn waybars_json_is_understood() {
        let line = r#"{"text":"<b>3</b> &amp; 4","tooltip":"a\nb","class":["x","critical"],
            "percentage":140.2,"alt":"z","icon":"cpu","more":1}"#
            .replace('\n', " ");
        let output = Output::of_line(line.as_bytes());
        assert_eq!(output.text, "3 & 4");
        assert_eq!(output.tooltip.as_deref(), Some("a\nb"));
        assert_eq!(output.classes, ["x", "critical"]);
        assert_eq!(output.percentage, Some(100));
        assert_eq!(output.icon.as_deref(), Some("cpu"));
        let number = Output::of_line(br#"{"text": 7, "class": "good"}"#);
        assert_eq!((number.text.as_str(), number.classes.len()), ("7", 1));
    }

    #[test]
    fn a_panel_comes_along_and_a_bad_one_changes_nothing() {
        let with = Output::of_line(br#"{"text":"1","panel":{"title":"T"}}"#);
        assert_eq!(with.panel.as_ref().map(|p| p.title.as_str()), Some("T"));
        let of_run = Output::of_run(br#"{"text":"1","panel":{"title":"T"}}"#);
        assert_eq!(of_run, with);
        let without = Output::of_line(br#"{"text":"1","class":"x","tooltip":"t"}"#);
        assert_eq!(without.panel, None);
        for bad in ["7", "[]", "{}", r#"{"rows":4}"#, "null", r#""x""#] {
            let line = format!(r#"{{"text":"1","class":"x","tooltip":"t","panel":{bad}}}"#);
            assert_eq!(Output::of_line(line.as_bytes()), without, "{bad}");
        }
    }

    #[test]
    fn what_is_not_json_is_text_and_odd_values_are_nothing() {
        for line in ["{broken", "[1]", "{\"text\":", "1"] {
            assert_eq!(Output::of_line(line.as_bytes()).text, line);
        }
        let odd = br#"{"text": [], "tooltip": {}, "class": 4, "percentage": "5", "icon": ""}"#;
        assert_eq!(Output::of_line(odd), Output::default());
        assert_eq!(Output::of_line(b"\xff\x00ok").text, "\u{fffd}ok");
    }

    #[test]
    fn a_script_may_choose_its_glyph() {
        let glyph = |json: &str| Output::of_line(json.as_bytes()).glyph;
        assert_eq!(glyph(r#"{"glyph":"\u2600"}"#).as_deref(), Some("\u{2600}"));
        assert_eq!(
            glyph(r#"{"glyph":"12345678"}"#).as_deref(),
            Some("12345678")
        );
        let odd = [r#""123456789""#, "\"\"", r#""a\nb""#, "7", "[]", "null"];
        for odd in odd {
            assert_eq!(glyph(&format!(r#"{{"glyph":{odd}}}"#)), None, "{odd}");
        }
    }

    #[test]
    fn text_is_bounded_and_cleaned() {
        assert_eq!(clean(&"x".repeat(10_000), 5), "xxxxx");
        assert_eq!(clean("\u{1b}[31mred\u{1b}[0m\u{202e}\u{7}!", 99), "red!");
        assert_eq!(
            clean("a < b <span foreground='red'>c</span> <nope>", 99),
            "a < b c <nope>"
        );
        assert_eq!(clean("<span", 99), "<span");
        let many = format!(r#"{{"class": [{}"z"]}}"#, "\"a\",".repeat(100));
        assert_eq!(Output::of_line(many.as_bytes()).classes.len(), MAX_CLASSES);
    }
}
