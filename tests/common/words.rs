//! What a bar tells its scripts, for tests that run the example scripts.
#![allow(dead_code)] // each test file uses its own part

use std::path::{Path, PathBuf};

use specbar::i18n::Words;
use specbar::script::translations::Folder;

/// The words of the example scripts.
pub fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scripts/translations")
}

/// As a bar with `language = code` tells an example script.
pub fn told(code: &str) -> Vec<(String, String)> {
    let words = Words::choose(code, |_| None);
    let (told, problems) = Folder::Named(folder()).read(&words).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    told
}

/// The English texts of `en.toml`, handed over as a translation would be. A script must say
/// the same with them as without: its own English is that of the file.
pub fn english_handed_over() -> Vec<(String, String)> {
    let file: toml::Table = include_str!("../../examples/scripts/translations/en.toml")
        .parse()
        .unwrap();
    let mut told = vec![
        ("SPECBAR_LANG".to_owned(), "en".to_owned()),
        (
            "SPECBAR_DAYS".to_owned(),
            "Sun Mon Tue Wed Thu Fri Sat".to_owned(),
        ),
        (
            "SPECBAR_PLURAL".to_owned(),
            (0..200).map(|n| if n == 1 { 'o' } else { 'x' }).collect(),
        ),
    ];
    for (key, entry) in file["text"].as_table().unwrap() {
        let name = key;
        for (form, value) in entry.as_table().unwrap() {
            let variable = match form.as_str() {
                "where" => continue,
                "text" => format!("SPECBAR_TR_{name}"),
                form => format!("SPECBAR_TR_{name}_{form}"),
            };
            told.push((variable, value.as_str().unwrap().to_owned()));
        }
    }
    told
}
