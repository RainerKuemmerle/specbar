//! The files of `translations/`: complete, with the placeholders and plural forms of each
//! language, and the script words as the scripts know them.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use specbar::i18n::{FILES, Key, Language, SCRIPT_PREFIX};

fn file(code: &str) -> &'static str {
    let found = FILES.iter().find(|(c, _)| *c == code);
    found.unwrap_or_else(|| panic!("no {code}.toml")).1
}

fn english() -> Language {
    let (english, problems) = Language::read(file("en"), None);
    assert!(problems.is_empty(), "en.toml: {problems:#?}");
    english
}

#[test]
fn every_language_is_complete_and_whole() {
    let english = english();
    let codes: Vec<&str> = FILES.iter().map(|(code, _)| *code).collect();
    for code in ["de", "en", "es", "fr", "it", "nl", "pl", "pt"] {
        assert!(codes.contains(&code), "{code}");
    }
    let mut wrong = Vec::new();
    for (code, text) in FILES {
        if *code != "en" {
            let problems = Language::read(text, Some(&english)).1;
            wrong.extend(problems.into_iter().map(|p| format!("{code}.toml: {p}")));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_keys_are_those_of_the_program_and_of_the_scripts() {
    let english = english();
    let of_file: BTreeSet<&str> = english.keys().collect();
    let of_program: BTreeSet<&str> = Key::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(of_program.len(), Key::ALL.len());
    let bar: BTreeSet<&str> = of_file
        .iter()
        .copied()
        .filter(|k| !k.starts_with(SCRIPT_PREFIX))
        .collect();
    assert_eq!(bar, of_program);

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scripts");
    let scripts: String = fs::read_dir(dir)
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    // A word is named as it is asked for: in shell, in awk or in jq, the last without the
    // script's own prefix.
    for key in of_file.iter().filter_map(|k| k.strip_prefix(SCRIPT_PREFIX)) {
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
