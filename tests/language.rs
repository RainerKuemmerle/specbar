//! The language of a running bar, with a compositor played by hand: what it tells its scripts
//! shows which it speaks.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::Fake;
use common::session::{Popups, Session};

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

/// `top` above a script that notes what it is told, once for each start.
fn config(dir: &str, top: &str) -> String {
    format!(
        "{top}\n[panel]\nitems = [\"script:a\"]\n[script.a]\n\
         exec = \"cd '{dir}' && echo \\\"$SPECBAR_LANG|$SPECBAR_TR_weather_today|$SPECBAR_DAYS\\\" \
         >>told && sleep 30\"\n"
    )
}

impl Rig {
    fn start(name: &str, env: &[(&str, &str)], top: &str) -> Self {
        let mut fake = Fake::new();
        for (name, value) in env {
            fake.set_env(name, value);
        }
        let dir = std::env::temp_dir().join(format!("specbar-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let text = config(dir.to_str().unwrap(), top);
        let popups = Popups {
            config: &text,
            version: None,
        };
        let mut session = Session::start_all(false, false, None, fake, popups);
        session.drain();
        Self {
            session,
            dir: Dir(dir),
        }
    }

    /// What the script was told at its start number `count`, from 1.
    fn told(&self, count: usize) -> String {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let text = std::fs::read_to_string(self.dir.0.join("told")).unwrap_or_default();
            if let Some(line) = text.split_inclusive('\n').nth(count - 1)
                && line.ends_with('\n')
            {
                return line.trim_end().to_owned();
            }
            assert!(Instant::now() < until, "start {count} of {text:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn save(&mut self, top: &str) {
        let text = config(self.dir.0.to_str().unwrap(), top);
        self.session.drain();
        self.session.save(&text);
    }
}

#[test]
fn the_bar_speaks_the_sessions_language_and_follows_the_file() {
    let mut rig = Rig::start("session", &[("LANG", "de_DE.UTF-8")], "");
    assert_eq!(rig.told(1), "de|Heute|So Mo Di Mi Do Fr Sa");
    // The configuration wins, and a change takes effect in the running bar.
    rig.save("language = \"pl\"");
    assert_eq!(rig.told(2), "pl|Dziś|nie pon wto śro czw pią sob");
    rig.save("language = \"en\"");
    assert_eq!(rig.told(3), "en||");
    // A mistake leaves the language as it was.
    rig.save("language = \"german\"");
    rig.save("");
    assert_eq!(rig.told(4), "de|Heute|So Mo Di Mi Do Fr Sa");
    rig.session.end();
}

#[test]
fn without_a_translation_the_bar_speaks_english() {
    let rig = Rig::start("czech", &[("LANG", "cs_CZ.UTF-8")], "");
    assert_eq!(rig.told(1), "en||");
    rig.session.end();
    let rig = Rig::start("posix", &[("LC_ALL", "C"), ("LANGUAGE", "de")], "");
    assert_eq!(rig.told(1), "en||");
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
