//! The key tables of `docs/configuration.md`, for the tests of the guide and of the schema.

use std::fs;
use std::path::Path;

pub const GUIDE: &str = "docs/configuration.md";

/// A row of a key table of the guide. Each test that uses them reads some of it.
#[allow(dead_code)]
pub struct Row {
    /// The name in the section's heading, such as `panel` or `background.NAME`.
    pub section: String,
    pub key: String,
    pub kind: String,
    pub default: String,
    pub example: String,
    pub meaning: String,
}

/// The text between the first pair of backticks, if the cell is nothing else.
pub fn code(cell: &str) -> Option<&str> {
    cell.strip_prefix('`')?.strip_suffix('`')
}

pub fn rows() -> Vec<Row> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(GUIDE);
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut rows = Vec::new();
    let mut section = None;
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            section = code(heading).map(|h| h.trim_matches(['[', ']']).to_owned());
            if heading == "Theme and palette" || heading == "Language" {
                section = Some("top level".to_owned());
            }
            continue;
        }
        let Some(section) = &section else {
            continue;
        };
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        // | key | type | default | example | meaning |
        let [_, key, kind, default, example, meaning, _] = cells[..] else {
            continue;
        };
        let Some(key) = code(key) else {
            continue;
        };
        assert!(!meaning.is_empty(), "{section}.{key}: no meaning");
        rows.push(Row {
            section: section.clone(),
            key: key.to_owned(),
            kind: kind.to_owned(),
            default: default.to_owned(),
            example: example.to_owned(),
            meaning: meaning.to_owned(),
        });
    }
    rows
}
