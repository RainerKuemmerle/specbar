//! The language of a running bar, with a compositor played by hand: what it tells its scripts
//! shows which it speaks, also with the translations beside a script.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::Fake;
use common::session::{Popups, Session};

/// Longer than a change takes to be read and a command to start.
const SETTLED: Duration = Duration::from_millis(1500);

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Rig {
    session: Session,
    dir: Dir,
}

/// Notes what it is told, once for each start.
const SCRIPT: &str = r#"cd "$(dirname "$0")" || exit
env | grep '^SPECBAR_' | grep -v 'BACKLIGHT\|SUPERVISOR' | sed 's/=.*//' | sort | tr '\n' ' ' >>names
echo >>names
echo "$SPECBAR_LANG|$SPECBAR_TR_today|$SPECBAR_DAYS" >>told
sleep 30
"#;

fn translation(rule: &str, locale: &str, today: &str) -> String {
    format!("[language]\nplural = '{rule}'\nlocale = '{locale}'\n[text]\ntoday = '{today}'\n")
}

/// `top` above the script, whose table also has `table`.
fn config(dir: &str, top: &str, table: &str) -> String {
    format!(
        "{top}\n[panel]\nitems = [\"script:a\"]\n[script.a]\n\
         exec = \"sh '{dir}/a.sh'\"\n{table}\n"
    )
}

impl Rig {
    /// With the files `files`, by their paths from the script's directory.
    fn start(
        name: &str,
        env: &[(&str, &str)],
        files: &[(&str, &str)],
        top: &str,
        table: &str,
    ) -> Self {
        let mut fake = Fake::new();
        for (name, value) in env {
            fake.set_env(name, value);
        }
        let dir = Dir(std::env::temp_dir().join(format!("specbar-{name}-{}", std::process::id())));
        std::fs::create_dir_all(&dir.0).unwrap();
        std::fs::write(dir.0.join("a.sh"), SCRIPT).unwrap();
        for (path, text) in files {
            write(&dir, path, text);
        }
        let text = config(dir.0.to_str().unwrap(), top, table);
        let popups = Popups {
            config: &text,
            version: None,
        };
        let mut session = Session::start_all(false, false, None, fake, popups);
        session.drain();
        Self { session, dir }
    }

    fn lines(&self, file: &str) -> Vec<String> {
        let text = std::fs::read_to_string(self.dir.0.join(file)).unwrap_or_default();
        let whole = text.split_inclusive('\n').filter(|l| l.ends_with('\n'));
        whole.map(|l| l.trim_end().to_owned()).collect()
    }

    /// What the script was told at its start number `count`, from 1.
    fn told(&self, count: usize) -> String {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(line) = self.lines("told").get(count - 1) {
                return line.clone();
            }
            assert!(
                Instant::now() < until,
                "start {count} of {:?}",
                self.lines("told")
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Not started again.
    fn still(&mut self, count: usize) {
        std::thread::sleep(SETTLED);
        self.session.drain();
        assert_eq!(self.lines("told").len(), count, "{:?}", self.lines("told"));
    }

    fn save(&mut self, top: &str, table: &str) {
        let text = config(self.dir.0.to_str().unwrap(), top, table);
        self.session.drain();
        self.session.save(&text);
    }
}

fn write(dir: &Dir, path: &str, text: &str) {
    let path = dir.0.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn the_bar_speaks_the_sessions_language_and_follows_the_file() {
    let de = translation("one_other", "de_DE", "Heute");
    let pl = translation("polish", "pl_PL", "Dziś");
    let files = [
        ("translations/de.toml", &*de),
        ("translations/pl.toml", &*pl),
    ];
    let env = [("LANG", "de_DE.UTF-8")];
    let mut rig = Rig::start("session", &env, &files, "", "");
    assert_eq!(rig.told(1), "de|Heute|So Mo Di Mi Do Fr Sa");
    // The configuration wins, and a change takes effect in the running bar.
    rig.save("language = \"pl\"", "");
    assert_eq!(rig.told(2), "pl|Dziś|nie pon wto śro czw pią sob");
    rig.save("language = \"en\"", "");
    assert_eq!(rig.told(3), "en||");
    // A mistake leaves the language as it was.
    rig.save("language = \"german\"", "");
    rig.save("", "");
    assert_eq!(rig.told(4), "de|Heute|So Mo Di Mi Do Fr Sa");
    rig.session.end();
}

#[test]
fn without_a_translation_the_bar_speaks_english() {
    let rig = Rig::start("czech", &[("LANG", "cs_CZ.UTF-8")], &[], "", "");
    assert_eq!(rig.told(1), "en||");
    rig.session.end();
    let env = [("LC_ALL", "C"), ("LANGUAGE", "de")];
    let rig = Rig::start("posix", &env, &[], "", "");
    assert_eq!(rig.told(1), "en||");
    rig.session.end();
}

#[test]
fn a_script_may_speak_a_language_that_the_bar_has_not() {
    let cs = translation("czech", "cs_CZ", "Dnes");
    let files = [("translations/cs.toml", &*cs)];
    let rig = Rig::start("foreign", &[("LANG", "cs_CZ.UTF-8")], &files, "", "");
    assert!(rig.told(1).starts_with("cs|Dnes|Ne Po "), "{}", rig.told(1));
    rig.session.end();
}

#[test]
fn a_folder_and_its_files_are_followed_while_the_bar_runs() {
    let env = [("LANG", "de_DE.UTF-8")];
    let mut rig = Rig::start("follow", &env, &[], "", "");
    // Without a folder: what the bar tells every script, and nothing else.
    let plain = "de||So Mo Di Mi Do Fr Sa";
    assert_eq!(rig.told(1), plain);
    assert_eq!(
        rig.lines("names")[0],
        "SPECBAR_DAYS SPECBAR_LANG SPECBAR_PLURAL"
    );
    // It appears.
    write(
        &rig.dir,
        "translations/de.toml",
        &translation("one_other", "de_DE", "Heute"),
    );
    assert_eq!(rig.told(2), "de|Heute|So Mo Di Mi Do Fr Sa");
    // A change that says the same starts nothing.
    let same = format!(
        "# a comment\n{}",
        translation("one_other", "de_DE", "Heute")
    );
    write(&rig.dir, "translations/de.toml", &same);
    rig.still(2);
    write(
        &rig.dir,
        "translations/de.toml",
        &translation("one_other", "de_DE", "Jetzt"),
    );
    assert_eq!(rig.told(3), "de|Jetzt|So Mo Di Mi Do Fr Sa");
    // And goes.
    std::fs::remove_dir_all(rig.dir.0.join("translations")).unwrap();
    assert_eq!(rig.told(4), plain);
    let output = rig.session.finish();
    assert!(!output.contains("translations"), "{output}");
}

#[test]
fn a_mistake_is_said_once_and_the_bar_runs_on() {
    let env = [("LANG", "de_DE.UTF-8")];
    let files = [("translations/de.toml", "[text\n")];
    let mut rig = Rig::start("broken", &env, &files, "", "");
    let plain = "de||So Mo Di Mi Do Fr Sa";
    assert_eq!(rig.told(1), plain);
    // Read again, with another configuration and after another change of the file.
    rig.save("", "max_length = 10");
    write(&rig.dir, "translations/de.toml", "[text\n\n");
    rig.still(1);
    // A folder that is named and is not there.
    rig.save("", "translations = \"none\"");
    rig.still(1);
    rig.save("", "translations = \"none\"\nmax_length = 11");
    rig.still(1);
    let output = rig.session.finish();
    let said: Vec<&str> = output
        .lines()
        .filter(|l| l.contains("translations"))
        .collect();
    assert_eq!(said.len(), 2, "{output}");
    assert!(said[0].starts_with("specbar: translations: /"), "{output}");
    assert!(
        said[0].contains("translations/de.toml: not TOML: line 1"),
        "{output}"
    );
    assert!(said[1].contains("/none: No such file"), "{output}");
}

#[test]
fn a_named_folder_takes_the_place_of_the_one_beside() {
    let de = translation("one_other", "de_DE", "Heute");
    let other = translation("one_other", "de_DE", "Anderswo");
    let files = [("translations/de.toml", &*de), ("other/de.toml", &*other)];
    let env = [("LANG", "de_DE.UTF-8")];
    // Relative to the configuration file, which the tests have in a directory of its own.
    let dir = std::env::temp_dir().join(format!("specbar-named-{}", std::process::id()));
    let table = format!("translations = \"{}/other\"", dir.display());
    let rig = Rig::start("named", &env, &files, "", &table);
    assert!(rig.told(1).starts_with("de|Anderswo|"), "{}", rig.told(1));
    rig.session.end();
}

#[test]
fn a_value_that_is_no_code_is_an_error_at_the_start() {
    let error = specbar::Config::parse("language = \"german\"")
        .unwrap_err()
        .to_string();
    assert!(error.contains("line 1"), "{error}");
    assert!(error.contains("language: expected a code"), "{error}");
}
