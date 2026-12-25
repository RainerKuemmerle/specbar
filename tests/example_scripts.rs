//! `examples/scripts/notifications.sh`, `disk.sh` and `updates.sh` with made-up programs as all
//! that is in `PATH` besides the shell's tools: no notification daemon, bus, disk or package
//! manager of the machine is asked.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use specbar::script::Output;

#[path = "common/words.rs"]
mod words;

const TOOLS: [&str; 5] = ["sh", "awk", "sed", "tr", "cat"];

fn which(name: &str) -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("no {name}"))
}

/// A `PATH` of one test's own.
struct Rig {
    dir: PathBuf,
    /// What the bar would tell the script.
    told: Vec<(String, String)>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Rig {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("specbar-example-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        for tool in TOOLS {
            symlink(which(tool), dir.join("bin").join(tool)).unwrap();
        }
        Self {
            dir,
            told: Vec::new(),
        }
    }

    /// A program of the test's, in place of the real one.
    fn stub(&self, name: &str, script: &str) {
        let path = self.dir.join("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn file(&self, name: &str, text: &str) {
        fs::write(self.dir.join(name), text).unwrap();
    }

    /// What the script prints, a line each.
    fn run(&self, script: &str, args: &[&str]) -> Vec<Output> {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("examples/scripts")
            .join(script);
        let out = Command::new(self.dir.join("bin/sh"))
            .arg(script)
            .args(args)
            .env_clear()
            .env("PATH", self.dir.join("bin"))
            .env("FAKE", &self.dir)
            .env("PROC", &self.dir)
            .env("SENSOR", self.dir.join("sensor"))
            .envs(self.told.iter().map(|(name, value)| (name, value)))
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        let text = String::from_utf8(out.stdout).unwrap();
        for line in text.lines() {
            let json: serde_json::Value = serde_json::from_str(line).expect(line);
            assert!(json.is_object(), "{line}");
        }
        text.lines()
            .map(|l| Output::of_line(l.as_bytes()))
            .collect()
    }

    fn one(&self, script: &str, args: &[&str]) -> Output {
        let mut all = self.run(script, args);
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0)
    }
}

/// Lines as `gdbus monitor` prints them.
const MONITOR: &str = "Monitoring signals on object /org/freedesktop/Notifications owned by org.freedesktop.Notifications
The name org.freedesktop.Notifications does not have an owner
The name org.freedesktop.Notifications is owned by :1.7
/org/freedesktop/Notifications: org.freedesktop.Notifications.NotificationClosed (uint32 1, uint32 2)
/org/freedesktop/Notifications: org.freedesktop.DBus.Properties.PropertiesChanged ('org.dunstproject.cmd0', {'waitingLength': <uint32 3>}, @as [])
";

/// Says what it was called for; only `monitor` prints.
const GDBUS: &str = r#"echo "$1" >>"$FAKE/gdbus"
[ "$1" != monitor ] || cat "$FAKE/monitor""#;

#[test]
fn notifications_are_asked_for_only_when_dunst_says_so() {
    let rig = Rig::new("notifications");
    rig.file("monitor", MONITOR);
    rig.stub("gdbus", GDBUS);
    // Paused with three waiting from the second time on.
    rig.stub(
        "dunstctl",
        r#"echo "$*" >>"$FAKE/asked"
n=0
while read -r line; do [ "$line" != is-paused ] || n=$((n + 1)); done <"$FAKE/asked"
case $1 in
is-paused) [ $n -gt 1 ] && echo true || echo false ;;
count) [ $n -gt 1 ] && echo 3 || echo 0 ;;
esac"#,
    );
    let all = rig.run("notifications.sh", &[]);
    assert_eq!(all.len(), 3, "{all:?}");
    // No owner: nothing.
    assert_eq!(all[0], Output::default());
    assert_eq!(all[1].text, "");
    assert_eq!(all[1].glyph.as_deref(), Some("\u{f009c}"));
    assert!(all[1].classes.is_empty());
    assert_eq!(all[2].text, "3");
    assert_eq!(all[2].glyph.as_deref(), Some("\u{f009b}"));
    assert_eq!(all[2].classes, ["warning"]);
    assert_eq!(all[2].tooltip.as_deref(), Some("Do not disturb: 3 waiting"));
    // Two times two questions: none without an owner or for another signal.
    let asked = fs::read_to_string(rig.dir.join("asked")).unwrap();
    assert_eq!(asked, "is-paused\ncount waiting\n".repeat(2));
    // Nothing that can start a daemon before the name has an owner.
    let gdbus = fs::read_to_string(rig.dir.join("gdbus")).unwrap();
    assert_eq!(gdbus, "wait\nmonitor\n");
}

#[test]
fn another_daemon_shows_nothing_and_a_missing_program_is_named() {
    let rig = Rig::new("other");
    rig.file("monitor", MONITOR);
    rig.stub("gdbus", GDBUS);
    rig.stub("dunstctl", "exit 1");
    let all = rig.run("notifications.sh", &[]);
    assert!(all.iter().all(|o| *o == Output::default()), "{all:?}");

    let rig = Rig::new("missing");
    rig.stub("sleep", "exit 0");
    let said = rig.one("notifications.sh", &[]);
    assert!(said.tooltip.unwrap().contains("dunstctl is not installed"));
}

/// Answers for the path that is asked, as `df -P -k` does.
const DF: &str = r#"for path; do :; done
echo 'Filesystem 1024-blocks Used Available Capacity Mounted on'
case $path in
/) echo '/dev/a 100 50 52428800 50% /' ;;
/nearly) echo '//host/My Share 100 92 2097152 92% /nearly' ;;
/full*) echo '/dev/c 100 99 1024 99% /full' ;;
*) echo "df: $path: No such file" >&2; exit 1 ;;
esac"#;

#[test]
fn disks_show_once_one_is_almost_full() {
    let rig = Rig::new("disk");
    rig.stub("df", DF);
    assert_eq!(rig.one("disk.sh", &[]), Output::default());
    assert_eq!(rig.one("disk.sh", &["/nearly:95"]), Output::default());

    let some = rig.one("disk.sh", &["/", "/nearly"]);
    assert_eq!(some.text, "92%");
    assert_eq!(some.classes, ["warning"]);
    assert_eq!(some.glyph.as_deref(), Some("\u{f02ca}"));
    assert_eq!(
        some.tooltip.as_deref(),
        Some("/: 50 % used, 50.0 GiB free\n/nearly: 92 % used, 2.0 GiB free")
    );

    let full = rig.one("disk.sh", &["/nearly", "/full"]);
    assert_eq!(
        (full.text.as_str(), &full.classes[..]),
        ("99%", &["critical".to_owned()][..])
    );
    // Thresholds of one's own.
    assert_eq!(rig.one("disk.sh", &["/:40:50"]).classes, ["critical"]);
    assert_eq!(rig.one("disk.sh", &["/:40"]).classes, ["warning"]);
    assert_eq!(rig.one("disk.sh", &["/nearly:99"]), Output::default());

    let gone = rig.one("disk.sh", &["/", "/no \"such\\ path"]);
    assert_eq!(gone.text, "?");
    assert!(
        gone.tooltip
            .unwrap()
            .contains("/no \"such\\ path: cannot be read"),
        "quoted as it is"
    );
}

/// What `apt-get -s -qq dist-upgrade` prints.
const PENDING: &str = "Inst libfoo1 [1.0-1] (1.0-2 Example:1/stable [amd64])
Inst security-tool [2:3.1] (2:3.2 Example:1/stable-security [amd64]) []
Inst brand-new (0.1 Example:1/stable [amd64])
Conf libfoo1 (1.0-2 Example:1/stable [amd64])
Remv old-thing [1.0]
";

#[test]
fn updates_are_counted_from_a_simulation() {
    let rig = Rig::new("updates");
    rig.file("pending", PENDING);
    rig.stub(
        "apt-get",
        r#"echo "$*" >>"$FAKE/asked"
cat "$FAKE/pending""#,
    );
    let out = rig.one("updates.sh", &[]);
    assert_eq!(out.text, "2");
    assert_eq!(out.classes, ["warning"]);
    assert_eq!(out.glyph.as_deref(), Some("\u{f03d5}"));
    assert_eq!(
        out.tooltip.as_deref(),
        Some("2 updates, 1 for security\nlibfoo1 1.0-1 to 1.0-2\nsecurity-tool 2:3.1 to 2:3.2")
    );
    // Simulated, and nothing else.
    let asked = fs::read_to_string(rig.dir.join("asked")).unwrap();
    assert_eq!(asked, "-s -qq -o Debug::NoLocking=true dist-upgrade\n");

    rig.file("pending", "");
    assert_eq!(rig.one("updates.sh", &[]), Output::default());

    let many: String = (0..25)
        .map(|i| format!("Inst p{i} [1] (2 Example:1/stable [all])\n"))
        .collect();
    rig.file("pending", &many);
    let out = rig.one("updates.sh", &[]);
    assert_eq!(out.text, "25");
    assert!(out.classes.iter().all(String::is_empty));
    assert!(out.tooltip.unwrap().ends_with("p9 1 to 2\nand 15 more"));

    rig.stub("apt-get", "exit 100");
    let failed = rig.one("updates.sh", &[]);
    assert!(failed.tooltip.unwrap().contains("cannot tell"));
}

/// Every example that can be run to an end, once, with what `rig` tells.
fn said(rig: &Rig) -> Vec<String> {
    let mut all = vec![
        rig.one("memory.sh", &[]),
        rig.one("temperature.sh", &[]),
        rig.one("disk.sh", &["/", "/nearly", "/nowhere"]),
        rig.one("updates.sh", &[]),
    ];
    all.extend(rig.run("notifications.sh", &[]));
    all.into_iter().filter_map(|o| o.tooltip).collect()
}

fn everything(name: &str, updates: usize) -> Rig {
    let rig = Rig::new(name);
    rig.file(
        "meminfo",
        "MemTotal: 16000000 kB\nMemAvailable: 4000000 kB\n",
    );
    rig.file("sensor", "51000\n");
    rig.stub("df", DF);
    let pending: String = (0..updates)
        .map(|i| format!("Inst p{i} [1] (2 Example:1/stable-security [all])\n"))
        .collect();
    rig.file("pending", &pending);
    rig.stub("apt-get", "cat \"$FAKE/pending\"");
    rig.file("monitor", MONITOR);
    rig.stub("gdbus", GDBUS);
    rig.stub(
        "dunstctl",
        "case $1 in is-paused) echo true ;; count) echo 2 ;; esac",
    );
    rig
}

#[test]
fn the_scripts_english_is_that_of_the_translation_file() {
    let mut rig = everything("english", 12);
    let alone = said(&rig);
    rig.told = words::english_handed_over();
    assert_eq!(said(&rig), alone);
    rig.told = words::told("en");
    assert_eq!(said(&rig), alone);
}

#[test]
fn the_scripts_say_it_in_the_bars_language() {
    let mut rig = everything("german", 1);
    rig.told = words::told("de");
    let german = said(&rig);
    assert_eq!(german[0], "Arbeitsspeicher 11,4 von 15,2 GiB");
    assert_eq!(german[1], "Temperatur 51\u{a0}°C");
    assert!(
        german[2].starts_with("/: 50\u{a0}% belegt, 50,0 GiB frei\n"),
        "{}",
        german[2]
    );
    assert!(
        german[2].ends_with("/nowhere: nicht lesbar"),
        "{}",
        german[2]
    );
    assert!(
        german[3].starts_with("1 Aktualisierung, davon 1 sicherheitsrelevant\np0 1 auf 2"),
        "{}",
        german[3]
    );
    assert_eq!(german[5], "Nicht stören: 2 wartend");
    for language in ["de", "fr", "es", "it", "pt", "nl", "pl"] {
        rig.told = words::told(language);
        for text in said(&rig) {
            assert!(!text.contains(['{', '}']), "{language}: {text}");
        }
    }
}

#[test]
fn counted_words_take_the_form_of_the_language() {
    for (language, count, expected) in [
        ("pl", 1, "1 aktualizacja"),
        ("pl", 2, "2 aktualizacje"),
        ("pl", 5, "5 aktualizacji"),
        ("pl", 22, "22 aktualizacje"),
        ("pl", 212, "212 aktualizacji"),
        ("fr", 1, "1 mise à jour"),
        ("fr", 2, "2 mises à jour"),
        ("de", 21, "21 Aktualisierungen"),
    ] {
        let mut rig = everything(&format!("plural-{language}-{count}"), count);
        rig.told = words::told(language);
        let tooltip = rig.one("updates.sh", &[]).tooltip.unwrap();
        assert!(tooltip.starts_with(&format!("{expected},")), "{tooltip}");
    }
}

#[test]
fn a_translation_with_quotes_keeps_the_output_whole() {
    let mut rig = everything("quotes", 1);
    let odd = r#"a "b" c\d {used} {total}"#;
    rig.told = [
        "memory_tooltip",
        "temperature_tooltip",
        "disk_line",
        "updates_count_one",
        "notifications_paused",
    ]
    .map(|name| (format!("SPECBAR_TR_{name}"), odd.to_owned()))
    .to_vec();
    // `run` reads every line as JSON.
    let all = said(&rig);
    assert!(
        all.iter().filter(|t| t.contains(r#""b" c\d"#)).count() >= 5,
        "{all:?}"
    );
}
