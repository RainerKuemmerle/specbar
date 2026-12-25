//! The `panel` of a script's JSON: a title, rows of cells and a footer, which a click on the
//! item opens. The bar knows nothing of what it is about. Everything is untrusted: bounded and
//! cleaned here, and what is not understood is left out. See `specs/028-forecast-panel/`.

use serde_json::{Map, Value};

use super::output::{class, clean, glyph};

/// The version of the field that this bar reads.
const VERSION: u64 = 1;
pub const MAX_ROWS: usize = 32;
pub const MAX_CELLS: usize = 8;
/// Characters of a title and of a cell's text.
const MAX_TEXT: usize = 64;
const MAX_FOOTER: usize = 256;
const MAX_FOOTER_LINES: usize = 4;

/// Where a cell's content goes in its column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    /// One line.
    pub text: String,
    /// Characters that stand for a picture, before the text.
    pub glyph: Option<String>,
    /// Which picks a colour.
    pub class: Option<String>,
    pub place: Place,
    pub large: bool,
}

impl Cell {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty() && self.glyph.is_none()
    }
}

/// What a click on the item shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Panel {
    /// One line.
    pub title: String,
    /// An empty row parts two blocks, whose columns are apart.
    pub rows: Vec<Vec<Cell>>,
    /// Newlines part its lines.
    pub footer: String,
}

/// One line of `value`, if it is a string or a number.
fn line(value: Option<&Value>, max: usize) -> String {
    match value {
        Some(Value::String(s)) => clean(s, max).replace('\n', " "),
        Some(Value::Number(n)) => clean(&n.to_string(), max),
        _ => String::new(),
    }
}

fn cell(value: &Value) -> Cell {
    let Value::Object(object) = value else {
        return Cell {
            text: line(Some(value), MAX_TEXT),
            ..Cell::default()
        };
    };
    let string = |key| object.get(key).and_then(Value::as_str);
    Cell {
        text: line(object.get("text"), MAX_TEXT),
        glyph: string("glyph").and_then(glyph),
        class: string("class").and_then(class),
        place: match string("align") {
            Some("center") => Place::Center,
            Some("right") => Place::Right,
            _ => Place::Left,
        },
        large: object.get("large") == Some(&Value::Bool(true)),
    }
}

impl Panel {
    /// The panel that `value` describes, if it has anything to show.
    pub fn parse(value: &Value) -> Option<Self> {
        let object: &Map<String, Value> = value.as_object()?;
        if object
            .get("version")
            .is_some_and(|v| v.as_u64() != Some(VERSION))
        {
            return None;
        }
        let rows = object.get("rows").and_then(Value::as_array);
        let rows: Vec<Vec<Cell>> = rows
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
            .take(MAX_ROWS)
            .map(|row| row.iter().take(MAX_CELLS).map(cell).collect())
            .collect();
        let footer = match object.get("footer") {
            Some(Value::String(s)) => {
                let cleaned = clean(s, MAX_FOOTER);
                let lines: Vec<&str> = cleaned
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .take(MAX_FOOTER_LINES)
                    .collect();
                lines.join("\n")
            }
            _ => String::new(),
        };
        let panel = Self {
            title: line(object.get("title"), MAX_TEXT),
            rows,
            footer,
        };
        let shown = panel.rows.iter().flatten().any(|c| !c.is_empty());
        (shown || !panel.title.is_empty() || !panel.footer.is_empty()).then_some(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Option<Panel> {
        Panel::parse(&serde_json::from_str(json).unwrap())
    }

    #[test]
    fn cells_are_strings_numbers_or_objects() {
        let panel = parse(
            r#"{"version":1,"title":"T","footer":"a\n\n b ","rows":[
                ["x", 7, {"glyph":"*","text":3,"class":"warning","align":"right","large":true}],
                [],
                [null, [], {"align":"odd","large":1,"glyph":""}, {"align":"center","text":"m"}]]}"#,
        )
        .unwrap();
        assert_eq!((panel.title.as_str(), panel.footer.as_str()), ("T", "a\nb"));
        assert_eq!(panel.rows.len(), 3);
        assert_eq!(panel.rows[0][0].text, "x");
        assert_eq!(panel.rows[0][1].text, "7");
        let full = &panel.rows[0][2];
        assert_eq!(
            (full.text.as_str(), full.glyph.as_deref()),
            ("3", Some("*"))
        );
        assert_eq!(full.class.as_deref(), Some("warning"));
        assert_eq!((full.place, full.large), (Place::Right, true));
        assert!(panel.rows[1].is_empty());
        assert!(panel.rows[2][..3].iter().all(|c| *c == Cell::default()));
        assert_eq!(panel.rows[2][3].place, Place::Center);
    }

    #[test]
    fn what_has_nothing_to_show_is_no_panel() {
        for json in [
            "null",
            "7",
            r#""panel""#,
            "[]",
            "{}",
            r#"{"rows":{}}"#,
            r#"{"rows":[[], [""], [null], 4, "row"]}"#,
            r#"{"title":" ","footer":5}"#,
            r#"{"version":2,"title":"T"}"#,
            r#"{"version":"1","title":"T"}"#,
        ] {
            assert_eq!(parse(json), None, "{json}");
        }
    }

    #[test]
    fn everything_is_bounded_and_cleaned() {
        let long = "x".repeat(5000);
        let row = vec![format!("\"{long}\""); 100].join(",");
        let rows = vec![format!("[{row}]"); 100].join(",");
        let footer = "l\\n".repeat(1000);
        let json = format!(r#"{{"title":"{long}","rows":[{rows}],"footer":"{footer}"}}"#);
        let panel = parse(&json).unwrap();
        assert_eq!(panel.title.len(), MAX_TEXT);
        assert_eq!(panel.rows.len(), MAX_ROWS);
        assert!(panel.rows.iter().all(|r| r.len() == MAX_CELLS));
        assert_eq!(panel.rows[0][0].text.len(), MAX_TEXT);
        assert_eq!(panel.footer.lines().count(), MAX_FOOTER_LINES);

        let hostile = parse(
            r#"{"title":"a\nb\u202e\u0007","rows":[[{"text":"<b>c</b>\u001b[31md\ne",
                "glyph":"123456789","class":""}, {"glyph":"a\nb","text":"f"}]]}"#,
        )
        .unwrap();
        assert_eq!(hostile.title, "a b");
        assert_eq!(hostile.rows[0][0].text, "cd e");
        assert_eq!(hostile.rows[0][0].glyph, None);
        assert_eq!(hostile.rows[0][0].class, None);
        assert_eq!(hostile.rows[0][1].glyph, None);
    }
}
