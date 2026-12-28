//! The user documentation against the program: every key is in the configuration guide with its
//! true default, every TOML example loads, and relative links and images exist.

#[path = "common/guide.rs"]
mod guide;

use std::fs;
use std::path::{Path, PathBuf};

use guide::{GUIDE, Row, code, rows};
use specbar::Config;
use specbar::config::{Help, Shape, shape};
use specbar::i18n::Words;
use specbar::script::translations::Folder;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: impl AsRef<Path>) -> String {
    let path = root().join(path);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// README.md and the guides.
fn documents() -> Vec<PathBuf> {
    let mut files = vec![PathBuf::from("README.md")];
    for entry in fs::read_dir(root().join("docs")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "md") {
            files.push(path.strip_prefix(root()).unwrap().to_owned());
        }
    }
    files.sort();
    files
}

trait Files {
    fn table(&self) -> String;
    fn file(&self, value: &str) -> String;
}

impl Files for Row {
    /// The table of the section, empty. `box` stands for `NAME`: several items use it, so that
    /// what a key changes can be seen.
    fn table(&self) -> String {
        if self.section == "top level" {
            return String::new();
        }
        if self.section == "script.NAME" {
            // What every script must have, and what `timeout` needs.
            let interval = if self.key == "timeout" {
                "interval = 60\n"
            } else {
                ""
            };
            return format!("[script.box]\nexec = \"c\"\n{interval}");
        }
        if self.section == "group.NAME" {
            // What every group must have.
            return "[group.box]\nitems = [\"clock\"]\n".to_owned();
        }
        if self.section == "calendar.clocks" {
            return "[[calendar.clocks]]\n".to_owned();
        }
        if self.section == "monitor" {
            // Which every section must have.
            return "[[monitor]]\nname = \"DP-1\"\n".to_owned();
        }
        if self.section == "clock.lines" {
            // A line with what every line must have.
            return "[[clock.lines]]\nformat = \"%H\"\nfont = \"Sans 8\"\n".to_owned();
        }
        let table = format!("[{}]\n", self.section.replace("NAME", "box"));
        if self.section == "button.NAME" {
            // What every button must have.
            return format!("{table}glyph = \"g\"\ncommand = \"c\"\n");
        }
        table
    }

    /// A file that sets this row's key to `value`.
    fn file(&self, value: &str) -> String {
        let key = &self.key;
        if self.section == "monitor" && key == "name" {
            return format!("[[monitor]]\nname = {value}\n");
        }
        if self.section == "group.NAME" && key == "items" {
            return format!("[group.box]\nitems = {value}\n");
        }
        if self.section == "script.NAME" && key == "exec" {
            return format!("[script.box]\nexec = {value}\n");
        }
        if self.section == "button.NAME" {
            // The key under test in place of the one that the table has, or of the other face.
            let replaced = match key.as_str() {
                "icon" => "glyph",
                "menu" => "command",
                key => key,
            };
            let table: String = self
                .table()
                .lines()
                .filter(|line| !line.starts_with(&format!("{replaced} =")))
                .map(|line| format!("{line}\n"))
                .collect();
            return format!("{table}{key} = {value}\n");
        }
        if self.section != "clock.lines" {
            return format!("{}{key} = {value}\n", self.table());
        }
        let other = match key.as_str() {
            "format" => "font = \"Sans 8\"",
            "font" => "format = \"%H\"",
            _ => "format = \"%H\"\nfont = \"Sans 8\"",
        };
        format!("[[clock.lines]]\n{other}\n{key} = {value}\n")
    }
}

/// Every key that a file may have, as section and key: as the types that read it say.
fn keys() -> Vec<(String, String)> {
    let Shape::Table(top) = shape() else {
        panic!("not a table");
    };
    let mut keys = Vec::new();
    for (name, shape) in &top {
        let (section, inner) = match shape {
            // Its keys are names of one's own.
            Shape::Map(of) if !matches!(**of, Shape::Table(_)) => continue,
            Shape::Map(of) => (format!("{name}.NAME"), &**of),
            Shape::List(of, _) => ((*name).to_owned(), &**of),
            Shape::Table(_) => ((*name).to_owned(), shape),
            _ => {
                keys.push(("top level".to_owned(), (*name).to_owned()));
                continue;
            }
        };
        add(&mut keys, &section, inner);
    }
    keys
}

fn add(keys: &mut Vec<(String, String)>, section: &str, table: &Shape) {
    let Shape::Table(inner) = table else {
        panic!("{section}: not a table");
    };
    for (key, shape) in inner {
        match shape {
            // `hover` and `pressed` of a background.
            Shape::Table(paint) => {
                for (colour, _) in paint {
                    keys.push((section.to_owned(), format!("{key}.{colour}")));
                }
            }
            shape => {
                keys.push((section.to_owned(), (*key).to_owned()));
                if let Shape::List(of, _) = shape
                    && matches!(**of, Shape::Table(_))
                {
                    let own = if *key == "horizontal_lines" {
                        continue;
                    } else {
                        format!("{section}.{key}")
                    };
                    add(keys, &own, of);
                }
            }
        }
    }
}

#[test]
fn every_key_is_in_the_guide() {
    let mut documented: Vec<(String, String)> =
        rows().into_iter().map(|r| (r.section, r.key)).collect();
    let mut keys = keys();
    keys.sort();
    documented.sort();
    let missing: Vec<_> = keys.iter().filter(|k| !documented.contains(k)).collect();
    assert!(missing.is_empty(), "not in {GUIDE}: {missing:?}");
    assert_eq!(documented, keys, "{GUIDE} has a row twice or for no key");
}

#[test]
fn every_item_and_action_is_in_the_guide() {
    let guide = read(GUIDE);
    let report = Config::parse("[panel]\nitems = [\"unknown\"]").unwrap_err();
    let Some(Help::Expected(items)) = &report.mistakes[0].help else {
        panic!("{report}");
    };
    let items = items.iter().map(|name| name.trim_matches('"'));
    let Shape::Table(top) = shape() else {
        panic!("not a table");
    };
    let taskbar = &top.iter().find(|t| t.0 == "taskbar").unwrap().1;
    let Shape::Table(taskbar) = taskbar else {
        panic!("not a table");
    };
    let Shape::Choice(actions) = &taskbar.iter().find(|k| k.0 == "mouse_left").unwrap().1 else {
        panic!("not a choice");
    };
    for name in items.chain(actions.iter().copied()) {
        assert!(guide.contains(&format!("`\"{name}\"`")), "{name:?}");
    }
}

#[test]
fn documented_defaults_and_examples_are_true() {
    for row in rows() {
        let at = format!("{}.{}", row.section, row.key);
        let load =
            |value: &str| Config::parse(&row.file(value)).unwrap_or_else(|e| panic!("{at}: {e}"));
        load(code(&row.example).unwrap_or_else(|| panic!("{at}: no example")));
        // Some keys have no value of their own to write down.
        let Some(value) = code(&row.default) else {
            assert!(
                ["required", "inherited"].contains(&row.default.as_str()),
                "{at}: no default"
            );
            continue;
        };
        // Writing the default out changes nothing.
        let empty = Config::parse(&row.table()).unwrap();
        assert!(load(value) == empty, "{at}: {value} is not the default");
    }
}

/// The `toml` blocks of a document, each with whether `<!-- defaults -->` precedes it.
fn toml_blocks(text: &str) -> Vec<(bool, String)> {
    let mut blocks = Vec::new();
    let mut lines = text.lines();
    let mut previous = "";
    while let Some(line) = lines.next() {
        if line == "```toml" {
            let block: Vec<&str> = lines.by_ref().take_while(|l| *l != "```").collect();
            blocks.push((previous == "<!-- defaults -->", block.join("\n")));
        }
        previous = line;
    }
    blocks
}

#[test]
fn toml_examples_load() {
    let mut defaults = 0;
    for file in documents() {
        for (are_defaults, block) in toml_blocks(&read(&file)) {
            let config = Config::parse(&block)
                .unwrap_or_else(|e| panic!("{}: {e}\n{block}", file.display()));
            if are_defaults {
                assert!(
                    config == Config::default(),
                    "{}: not the defaults",
                    file.display()
                );
                defaults += 1;
            }
        }
    }
    assert_eq!(defaults, 1, "the built-in backgrounds, in {GUIDE}");
}

/// The targets of Markdown links and images, and of HTML `src` and `href`.
fn targets(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for (start, end) in [("](", ')'), ("src=\"", '"'), ("href=\"", '"')] {
        for rest in text.split(start).skip(1) {
            found.extend(rest.split(end).next());
        }
    }
    found
}

#[test]
fn relative_links_and_images_exist() {
    let mut count = 0;
    for file in documents() {
        let dir = root().join(&file);
        let dir = dir.parent().unwrap();
        for target in targets(&read(&file)) {
            let path = target.split('#').next().unwrap();
            if path.is_empty() || path.contains("://") {
                continue;
            }
            assert!(
                dir.join(path).exists(),
                "{}: {target} does not exist",
                file.display()
            );
            count += 1;
        }
    }
    assert!(count > 5, "only {count} links found");
}

/// The block after `<!-- example: NAME -->`.
fn example<'a>(text: &'a str, name: &str) -> &'a str {
    let marker = format!("<!-- example: {name} -->\n```");
    let at = text
        .find(&marker)
        .unwrap_or_else(|| panic!("no example {name}"));
    let block = text[at + marker.len()..].split_once('\n').unwrap().1;
    block.split_once("\n```").unwrap().0
}

#[test]
fn the_example_of_a_translated_script_does_what_the_guide_says() {
    let guide = read("docs/translating.md");
    let dir = std::env::temp_dir().join(format!("specbar-guide-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("translations")).unwrap();
    std::fs::create_dir_all(dir.join("files")).unwrap();
    for name in ["downloads.sh", "translations/de.toml"] {
        std::fs::write(dir.join(name), format!("{}\n", example(&guide, name))).unwrap();
    }
    let script = dir.join("downloads.sh");
    let folder = Folder::of(None, &format!("sh '{}'", script.display()), None, &dir);
    let run = |language: &str| {
        let words = Words::choose(language, |_| None);
        let (told, problems) = folder.read(&words).expect("the folder beside it");
        assert!(problems.is_empty(), "{problems:?}");
        let out = std::process::Command::new("sh")
            .arg(&script)
            .arg(dir.join("files"))
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .envs(told)
            .output()
            .unwrap();
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(run("de"), "0\n0 Dateien in Downloads\n");
    assert_eq!(run("en"), "0\n0 files in Downloads\n");
    std::fs::write(dir.join("files/a"), "").unwrap();
    assert_eq!(run("de"), "1\n1 Datei in Downloads\n");
    assert_eq!(run("en"), "1\n1 file in Downloads\n");
    std::fs::remove_dir_all(&dir).unwrap();
}
