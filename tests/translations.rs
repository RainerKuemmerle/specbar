//! The files of `translations/` and of the example scripts: complete, with the placeholders and
//! plural forms of each language, and the scripts' words as they ask for them.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use specbar::i18n::{FILES, Key, Language, ScriptFile};

fn file(code: &str) -> &'static str {
    let found = FILES.iter().find(|(c, _)| *c == code);
    found.unwrap_or_else(|| panic!("no {code}.toml")).1
}

fn english() -> Language {
    let (english, problems) = Language::read(file("en"), None);
    assert!(problems.is_empty(), "en.toml: {problems:#?}");
    english
}

/// A file of the example scripts.
fn of_scripts(code: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scripts/translations");
    fs::read_to_string(dir.join(format!("{code}.toml"))).unwrap_or_else(|e| panic!("{code}: {e}"))
}

fn scripts_english() -> Language {
    let (english, problems) = Language::read(&of_scripts("en"), None);
    assert!(problems.is_empty(), "en.toml of the scripts: {problems:#?}");
    english
}

#[test]
fn every_language_is_complete_and_whole() {
    let english = english();
    let codes: Vec<&str> = FILES.iter().map(|(code, _)| *code).collect();
    for code in ["de", "en", "es", "fr", "it", "nl", "pl", "pt"] {
        assert!(codes.contains(&code), "{code}");
    }
    let scripts = scripts_english();
    let mut wrong = Vec::new();
    for (code, text) in FILES {
        if *code != "en" {
            let (bar, problems) = Language::read(text, Some(&english));
            wrong.extend(problems.into_iter().map(|p| format!("{code}.toml: {p}")));
            // The example scripts have every language of the bar, counted alike.
            let (own, problems) = Language::read(&of_scripts(code), Some(&scripts));
            wrong.extend(
                problems
                    .into_iter()
                    .map(|p| format!("scripts, {code}.toml: {p}")),
            );
            assert_eq!((own.rule, &own.locale), (bar.rule, &bar.locale), "{code}");
            // And within the bounds of any script's file.
            let (_, problems) = ScriptFile::read(&of_scripts(code)).unwrap();
            assert!(problems.is_empty(), "scripts, {code}.toml: {problems:#?}");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scripts/translations");
    let files = fs::read_dir(dir).unwrap().count();
    assert_eq!(files, FILES.len(), "a language that the bar has not");
}

#[test]
fn the_keys_are_those_of_the_program_and_of_the_scripts() {
    let english = english();
    let of_file: BTreeSet<&str> = english.keys().collect();
    let of_program: BTreeSet<&str> = Key::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(of_program.len(), Key::ALL.len());
    assert_eq!(of_file, of_program);

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scripts");
    let scripts: String = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| fs::read_to_string(path).unwrap())
        .collect();
    // A word is named as it is asked for: in shell, in awk or in jq, the last without the
    // script's own prefix.
    for key in scripts_english().keys() {
        let in_weather = key.strip_prefix("weather_").is_some_and(|name| {
            name.starts_with("code_")
                || scripts.contains(&format!("\"{name}\""))
                // A counted one, with its form after the name.
                || scripts.contains(&format!("\"{name}_"))
        });
        assert!(
            in_weather
                || scripts.contains(&format!("\"{key}"))
                || scripts.contains(&format!("word {key} "))
                || scripts.contains(&format!("problem {key} "))
                || scripts.contains(&format!("problem {key} \\")),
            "no script says {key}"
        );
    }
}
