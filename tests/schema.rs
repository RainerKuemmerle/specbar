//! `schema/specbar.schema.json`, the JSON schema for editors, against the program: it is made
//! here from the keys and kinds that the code reads and from the guide's words, so that neither
//! a new key nor a removed one can be missed. After a change, write it again with
//! `SCHEMA_WRITE=1 cargo test --test schema`.

#[path = "common/guide.rs"]
mod guide;

use std::path::Path;

use guide::{Row, code, rows};
use serde_json::{Map, Value, json};
use specbar::Config;
use specbar::config::{Help, Shape, shape};
use specbar::theme::BUILT_IN;

const FILE: &str = "schema/specbar.schema.json";
/// A colour, or a name of one, each with an opacity.
const COLOUR: &str = "^ *(#[0-9a-fA-F]{6}|[a-z0-9_-]+)( +[0-9]{1,3})? *$";
/// Of a button or a script.
const NAME: &str = "^[A-Za-z0-9_-]+$";
const BACKGROUNDS: [&str; 7] = [
    "none",
    "box",
    "active",
    "task-active",
    "item",
    "cell",
    "tooltip",
];

/// The items that `panel.items` takes, as the program lists them.
fn items() -> Vec<String> {
    let report = Config::parse("[panel]\nitems = [\"unknown\"]").unwrap_err();
    let Some(Help::Expected(names)) = &report.mistakes[0].help else {
        panic!("{report}");
    };
    let names = names.iter().map(|name| name.trim_matches('"').to_owned());
    names.filter(|name| !name.ends_with(":NAME")).collect()
}

/// The range in a type of the guide, such as "integer, 1 to 1000".
fn range(kind: &str) -> Option<(i64, i64)> {
    let (before, after) = kind.split_once(" to ")?;
    let low = before.rsplit([' ', ',']).next()?.parse().ok()?;
    let high: String = after.chars().take_while(char::is_ascii_digit).collect();
    Some((low, high.parse().ok()?))
}

/// What the guide says in a cell, without its links and marks.
fn plain(cell: &str) -> String {
    let mut out = String::new();
    let mut rest = cell;
    while let Some((before, after)) = rest.split_once('[') {
        match after.split_once("](") {
            Some((text, link)) if !text.contains('[') => {
                out.push_str(before);
                out.push_str(text);
                rest = link.split_once(')').map_or("", |(_, after)| after);
            }
            _ => {
                out.push_str(before);
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.replace('`', "").replace("**", "")
}

fn colour() -> Value {
    json!({ "type": "string", "pattern": COLOUR })
}

/// Words that are offered, among any others.
fn offered(names: impl IntoIterator<Item = impl Into<String>>) -> Value {
    let names: Vec<String> = names.into_iter().map(Into::into).collect();
    json!({ "anyOf": [{ "enum": names }, { "type": "string" }] })
}

/// The schema of one value: of the key `key` of `section`, with what the guide says of its type.
fn value(section: &str, key: &str, shape: &Shape, kind: &str) -> Value {
    let background = key.ends_with("background");
    let colours = kind.contains("colour") || section.starts_with("background.");
    match shape {
        Shape::Bool => json!({ "type": "boolean" }),
        Shape::Integer => {
            let (low, high) = range(kind).unwrap_or_else(|| panic!("{section}.{key}: no range"));
            json!({ "type": "integer", "minimum": low, "maximum": high })
        }
        Shape::Text if background => offered(BACKGROUNDS),
        Shape::Text if key == "theme" => offered(BUILT_IN.iter().map(|t| t.0)),
        Shape::Text if colours || key == "accent" => colour(),
        Shape::Text if kind.starts_with("up to 8") => json!({ "type": "string", "maxLength": 8 }),
        Shape::Text => json!({ "type": "string" }),
        Shape::Choice(choices) => json!({ "enum": choices }),
        Shape::List(of, _) if key == "icon_asb" || key.ends_with("_asb") => {
            assert_eq!(**of, Shape::Integer);
            let part = |low| json!({ "type": "integer", "minimum": low, "maximum": 100 });
            json!({
                "type": "array",
                "items": [part(0), part(-100), part(-100)],
                "minItems": 3,
                "maxItems": 3,
            })
        }
        Shape::List(of, length) => {
            let element = if key == "items" {
                // In a group, neither the taskbar nor a group.
                let grouped = section == "group.NAME";
                let mut names = items();
                names.retain(|name| !grouped || name != "taskbar");
                let mut any = vec![
                    json!({ "enum": names }),
                    json!({ "type": "string", "pattern": "^button:" }),
                    json!({ "type": "string", "pattern": "^script:" }),
                ];
                if !grouped {
                    any.push(json!({ "type": "string", "pattern": "^group:" }));
                }
                json!({ "anyOf": any })
            } else {
                value(section, key, of, kind)
            };
            let mut list = json!({ "type": "array", "items": element });
            let bounds = match (length, range(kind)) {
                (Some(length), _) => Some((*length as i64, *length as i64)),
                (None, range) if key == "lines" || key == "horizontal_lines" => {
                    range.or(Some((1, 4)))
                }
                (None, _) if key == "clocks" => Some((0, 8)),
                (None, range) if key.ends_with("icons") => range.or(Some((1, 101))),
                _ => None,
            };
            if let Some((low, high)) = bounds {
                list["minItems"] = low.into();
                list["maxItems"] = high.into();
            }
            list
        }
        Shape::Map(of) => {
            let kind = if key == "states" { "colour" } else { kind };
            json!({ "type": "object", "additionalProperties": value(section, key, of, kind) })
        }
        Shape::Table(_) => panic!("{section}.{key}: a table"),
    }
}

/// The schema of a table whose rows are those of `section`.
fn table(section: &str, keys: &[(&str, Shape)], rows: &[Row]) -> Value {
    let mut properties = Map::new();
    for (key, shape) in keys {
        let row = rows.iter().find(|r| r.section == section && r.key == *key);
        let mut schema = match shape {
            // `hover` and `pressed` of a background, documented as `hover.fill`.
            Shape::Table(inner) => {
                let mut tables = Map::new();
                for (name, shape) in inner {
                    let dotted = format!("{key}.{name}");
                    let row = rows
                        .iter()
                        .find(|r| r.section == section && r.key == dotted);
                    let row = row.unwrap_or_else(|| panic!("{section}.{dotted}: no row"));
                    let mut schema = value(section, name, shape, &row.kind);
                    schema["description"] = plain(&row.meaning).into();
                    tables.insert((*name).to_owned(), schema);
                }
                json!({ "type": "object", "additionalProperties": false, "properties": tables })
            }
            // The tables inside `[clock]` and `[calendar]`, which have sections of their own.
            Shape::List(of, _) if matches!(**of, Shape::Table(_)) => {
                let Shape::Table(inner) = &**of else {
                    unreachable!()
                };
                let own = match *key {
                    "clocks" => "calendar.clocks",
                    _ => "clock.lines",
                };
                let mut element = self::table(own, inner, rows);
                if own == "clock.lines" {
                    element["required"] = json!(["format", "font"]);
                }
                let row = row.unwrap_or_else(|| panic!("{section}.{key}: no row"));
                let (low, high) = if *key == "clocks" { (0, 8) } else { (1, 4) };
                json!({ "type": "array", "items": element, "minItems": low, "maxItems": high })
                    .tap(|list| list["description"] = plain(&row.meaning).into())
            }
            shape => {
                let row = row.unwrap_or_else(|| panic!("{section}.{key}: no row in the guide"));
                value(section, key, shape, &row.kind)
            }
        };
        if let Some(row) = row {
            let mut said = plain(&row.meaning);
            if let Some(default) = code(&row.default) {
                said = format!("{said}\n\nDefault: {default}");
            }
            schema["description"] = said.into();
        }
        properties.insert((*key).to_owned(), schema);
    }
    json!({ "type": "object", "additionalProperties": false, "properties": properties })
}

trait Tap: Sized {
    fn tap(mut self, change: impl FnOnce(&mut Self)) -> Self {
        change(&mut self);
        self
    }
}

impl Tap for Value {}

fn generate() -> Value {
    let rows = rows();
    let Shape::Table(top) = shape() else {
        panic!("not a table");
    };
    let mut properties = Map::new();
    for (name, shape) in &top {
        let row = rows
            .iter()
            .find(|r| r.section == "top level" && r.key == *name);
        let schema = match shape {
            Shape::Table(keys) => table(name, keys, &rows),
            Shape::Map(of) => match &**of {
                Shape::Table(keys) => {
                    let mut entry = table(&format!("{name}.NAME"), keys, &rows);
                    let one_of = |a: &str, b: &str| json!({ "oneOf": [{ "required": [a] }, { "required": [b] }] });
                    match *name {
                        "button" => {
                            entry["allOf"] =
                                json!([one_of("icon", "glyph"), one_of("command", "menu")]);
                        }
                        "script" => entry["required"] = json!(["exec"]),
                        "group" => {
                            entry["required"] = json!(["items"]);
                            entry["properties"]["items"]["minItems"] = 1.into();
                        }
                        _ => {}
                    }
                    let mut map = json!({ "type": "object", "additionalProperties": entry });
                    if *name != "background" {
                        map["propertyNames"] = json!({ "pattern": NAME });
                    }
                    map
                }
                _ => json!({ "type": "object", "additionalProperties": colour() }),
            },
            Shape::List(of, _) => {
                let Shape::Table(keys) = &**of else {
                    panic!("{name}");
                };
                let mut element = table(name, keys, &rows);
                element["anyOf"] =
                    json!([{ "required": ["name"] }, { "required": ["description"] }]);
                json!({ "type": "array", "items": element })
            }
            shape => {
                let row = row.unwrap_or_else(|| panic!("{name}: no row in the guide"));
                let mut schema = value("", name, shape, &row.kind);
                schema["description"] = plain(&row.meaning).into();
                schema
            }
        };
        properties.insert((*name).to_owned(), schema);
    }
    json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "title": "specbar configuration",
        "description": "config.toml of specbar. What it cannot say, such as whether a button \
                        that is named exists, `specbar --check` does.",
        "type": "object",
        "additionalProperties": false,
        "properties": properties,
    })
}

fn written() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FILE);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{FILE}: {e}"));
    serde_json::from_str(&text).unwrap()
}

#[test]
fn the_schema_is_that_of_the_code() {
    let made = serde_json::to_string_pretty(&generate()).unwrap() + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FILE);
    if std::env::var_os("SCHEMA_WRITE").is_some() {
        std::fs::write(&path, &made).unwrap();
    }
    let has = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        has == made,
        "{FILE} is not up to date: SCHEMA_WRITE=1 cargo test --test schema"
    );
}

/// The bounds of the schema are those that the program keeps to.
#[test]
fn the_bounds_are_the_programs() {
    let mut checked = 0;
    for row in rows() {
        let Some((low, high)) = range(&row.kind) else {
            continue;
        };
        let Some(example) = code(&row.example) else {
            continue;
        };
        if example.parse::<i64>().is_err() {
            continue;
        }
        let at = format!("{}.{}", row.section, row.key);
        let extra = match row.key.as_str() {
            "timeout" if row.section == "script.NAME" => "interval = 60\n",
            _ => "",
        };
        let table = match row.section.as_str() {
            "script.NAME" => format!("[script.box]\nexec = \"c\"\n{extra}"),
            "monitor" => "[[monitor]]\nname = \"a\"\n".to_owned(),
            "group.NAME" => "[group.box]\nitems = [\"clock\"]\n".to_owned(),
            section => format!("[{}]\n", section.replace("NAME", "box")),
        };
        let load = |n: i64| Config::parse(&format!("{table}{} = {n}\n", row.key));
        for good in [low, high] {
            load(good).unwrap_or_else(|e| panic!("{at} = {good}: {e}"));
        }
        for bad in [low - 1, high + 1] {
            assert!(load(bad).is_err(), "{at} = {bad} is taken");
        }
        checked += 1;
    }
    assert!(checked > 30, "{checked}");
}

/// The patterns that the schema has, matched without a library of them.
fn matches(pattern: &str, text: &str) -> bool {
    let word = |s: &str, extra: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
    };
    match pattern {
        NAME => word(text, "-_"),
        COLOUR => {
            let mut words = text.split(' ').filter(|w| !w.is_empty());
            let colour = words.next().is_some_and(|w| match w.strip_prefix('#') {
                Some(hex) => hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()),
                None => word(w, "-_") && !w.chars().any(|c| c.is_ascii_uppercase()),
            });
            let opacity = words
                .next()
                .is_none_or(|w| w.len() <= 3 && w.chars().all(|c| c.is_ascii_digit()));
            colour && opacity && words.next().is_none()
        }
        "^button:" => text.starts_with("button:"),
        "^script:" => text.starts_with("script:"),
        "^group:" => text.starts_with("group:"),
        other => panic!("a pattern that the test does not know: {other}"),
    }
}

/// Whether `value` fits `schema`, for the parts of JSON Schema that ours uses.
fn fits(value: &Value, schema: &Value) -> bool {
    let schema = schema.as_object().unwrap();
    let object = value.as_object();
    schema.iter().all(|(keyword, rule)| match keyword.as_str() {
        "$schema" | "title" | "description" => true,
        "type" => match rule.as_str().unwrap() {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "boolean" => value.is_boolean(),
            "integer" => value.is_i64(),
            other => panic!("{other}"),
        },
        "properties" => object.is_none_or(|object| {
            let rule = rule.as_object().unwrap();
            let mut known = object.iter().filter_map(|(k, v)| Some((v, rule.get(k)?)));
            known.all(|(v, s)| fits(v, s))
        }),
        "additionalProperties" => object.is_none_or(|object| {
            let known = schema.get("properties").and_then(Value::as_object);
            let mut other = object
                .iter()
                .filter(|(k, _)| known.is_none_or(|known| !known.contains_key(*k)));
            other.all(|(_, v)| rule.is_object() && fits(v, rule))
        }),
        "propertyNames" => object.is_none_or(|object| {
            let pattern = rule["pattern"].as_str().unwrap();
            object.keys().all(|k| matches(pattern, k))
        }),
        "required" => object.is_none_or(|object| {
            let mut names = rule.as_array().unwrap().iter();
            names.all(|n| object.contains_key(n.as_str().unwrap()))
        }),
        "allOf" => rule.as_array().unwrap().iter().all(|s| fits(value, s)),
        "anyOf" => rule.as_array().unwrap().iter().any(|s| fits(value, s)),
        "oneOf" => {
            let all = rule.as_array().unwrap().iter();
            all.filter(|s| fits(value, s)).count() == 1
        }
        "enum" => rule.as_array().unwrap().contains(value),
        "pattern" => value
            .as_str()
            .is_none_or(|text| matches(rule.as_str().unwrap(), text)),
        "maxLength" => value
            .as_str()
            .is_none_or(|text| text.chars().count() as u64 <= rule.as_u64().unwrap()),
        "minimum" => value.as_i64().is_none_or(|n| n >= rule.as_i64().unwrap()),
        "maximum" => value.as_i64().is_none_or(|n| n <= rule.as_i64().unwrap()),
        "minItems" => value
            .as_array()
            .is_none_or(|a| a.len() as u64 >= rule.as_u64().unwrap()),
        "maxItems" => value
            .as_array()
            .is_none_or(|a| a.len() as u64 <= rule.as_u64().unwrap()),
        "items" => value.as_array().is_none_or(|array| match rule.as_array() {
            Some(each) => array.iter().zip(each).all(|(v, s)| fits(v, s)),
            None => array.iter().all(|v| fits(v, rule)),
        }),
        other => panic!("a keyword that the test does not know: {other}"),
    })
}

fn json_of(text: &str) -> Value {
    let table: toml::Table = toml::from_str(text).unwrap();
    serde_json::to_value(table).unwrap()
}

#[test]
fn good_files_fit_the_schema() {
    let schema = written();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for file in ["config", "tint2", "icons"] {
        let path = root.join(format!("examples/{file}.toml"));
        files.push(std::fs::read_to_string(path).unwrap());
    }
    // Every example of the guide, and each key with its example.
    let docs = std::fs::read_dir(root.join("docs")).unwrap();
    let readme = root.join("README.md");
    for path in docs.map(|e| e.unwrap().path()).chain([readme]) {
        if path.extension().is_some_and(|e| e == "md") {
            let text = std::fs::read_to_string(path).unwrap();
            for block in text.split("\n```toml\n").skip(1) {
                files.push(block.split("\n```").next().unwrap().to_owned());
            }
        }
    }
    for row in rows() {
        let Some(example) = code(&row.example) else {
            continue;
        };
        let table = match row.section.as_str() {
            "top level" => String::new(),
            "script.NAME" if row.key == "exec" => "[script.a]\n".to_owned(),
            "script.NAME" if row.key == "timeout" => {
                "[script.a]\nexec = \"c\"\ninterval = 60\n".to_owned()
            }
            "script.NAME" => "[script.a]\nexec = \"c\"\n".to_owned(),
            "button.NAME" => match row.key.as_str() {
                "icon" => "[button.a]\ncommand = \"c\"\n".to_owned(),
                "glyph" => "[button.a]\ncommand = \"c\"\n".to_owned(),
                "command" | "menu" => "[button.a]\nglyph = \"g\"\n".to_owned(),
                _ => "[button.a]\nglyph = \"g\"\ncommand = \"c\"\n".to_owned(),
            },
            "monitor" if row.key == "name" => "[[monitor]]\n".to_owned(),
            "monitor" => "[[monitor]]\nname = \"a\"\n".to_owned(),
            "group.NAME" if row.key == "items" => "[group.a]\n".to_owned(),
            "group.NAME" => "[group.a]\nitems = [\"clock\"]\n".to_owned(),
            "calendar.clocks" => "[[calendar.clocks]]\n".to_owned(),
            "clock.lines" => {
                let mut table = "[[clock.lines]]\n".to_owned();
                for (key, value) in [("format", "\"%H\""), ("font", "\"Sans 8\"")] {
                    if row.key != key {
                        table += &format!("{key} = {value}\n");
                    }
                }
                table
            }
            section => format!("[{}]\n", section.replace("NAME", "a")),
        };
        files.push(format!("{table}{} = {example}\n", row.key));
    }
    assert!(files.len() > 250, "{}", files.len());
    for text in files {
        Config::parse(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert!(fits(&json_of(&text), &schema), "{text}");
    }
}

#[test]
fn bad_files_do_not() {
    let schema = written();
    for text in [
        "panle = 1",
        "[panel]\nwidht = 1",
        "[panel]\nsize = 0",
        "[panel]\nsize = \"42\"",
        "[panel]\nposition = \"middle\"",
        "[panel]\nitems = [\"clok\"]",
        "[panel]\npadding = [1]",
        "[panel]\nhover_icon_asb = [101, 0, 0]",
        "[panel]\nbackground = 1",
        "[clock]\ncolor = \"Red!\"",
        "[clock]\nlines = []",
        "[clock]\nlines = [{ format = \"%H\" }]",
        "[background.box]\nfil = \"#000000\"",
        "[background.box]\nhover = { border_width = 1 }",
        "[button.\"a b\"]\nglyph = \"g\"\ncommand = \"c\"",
        "[palette]\na = 1",
        "[button.a]\ncommand = \"c\"",
        "[button.a]\nglyph = \"g\"",
        "[button.a]\nglyph = \"g\"\nicon = \"i\"\ncommand = \"c\"",
        "[button.a]\nglyph = \"123456789\"\ncommand = \"c\"",
        "[script.a]\ninterval = 1",
        "[script.a]\nexec = \"c\"\nstates = { high = 1 }",
        "[[monitor]]\nsize = 30",
        "[[monitor]]\nname = \"a\"\npadding = [1, 1]",
        "[osd]\nshow = [\"battery\"]",
        "[taskbar]\nmouse_left = \"minimize\"",
        "[volume]\nstep = 101",
        "[calendar]\nweekend = [\"monday\", \"x\"]",
    ] {
        assert!(Config::parse(text).is_err(), "the program takes {text:?}");
        assert!(!fits(&json_of(text), &schema), "the schema takes {text:?}");
    }
}
