//! `script:` items in a running bar, with a compositor played by hand: run once for all
//! monitors, stopped with their item, and never left behind.

mod common;

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use common::session::{LEFT, Popups, REGISTRY, Session};
use common::{Fake, global};

/// Longer than a change takes to be read and a command to start.
const SETTLED: Duration = Duration::from_millis(700);

/// A directory of one test's own, removed with it.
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

/// A configuration with the script `a`, which keeps running, and `items`.
fn config(dir: &str, items: &str, extra: &str) -> String {
    format!(
        "[panel]\nitems = [{items}]\n[script.a]\n\
         exec = \"cd '{dir}' && cut -d' ' -f5 /proc/$$/stat >>groups && echo hi && sleep 30\"\n\
         {extra}\n"
    )
}

impl Rig {
    fn start(name: &str, extra: &str) -> Self {
        let fake = Fake::new();
        let dir = std::env::temp_dir().join(format!("specbar-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let text = config(dir.to_str().unwrap(), "\"script:a\"", extra);
        let popups = Popups {
            config: &text,
            version: None,
        };
        let mut session = Session::start_all(false, false, None, fake, popups);
        session.drain();
        let rig = Self {
            session,
            dir: Dir(dir),
        };
        rig.wait_for(1);
        rig
    }

    fn lines(&self, file: &str) -> Vec<String> {
        let text = std::fs::read_to_string(self.dir.0.join(file)).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    fn groups(&self) -> Vec<i32> {
        self.lines("groups")
            .iter()
            .filter_map(|l| l.parse().ok())
            .collect()
    }

    /// Waits until the command has been started `count` times.
    fn wait_for(&self, count: usize) {
        let until = Instant::now() + Duration::from_secs(10);
        while self.groups().len() < count {
            assert!(Instant::now() < until, "not started: {:?}", self.groups());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn save(&mut self, items: &str, extra: &str) {
        let text = config(self.dir.0.to_str().unwrap(), items, extra);
        self.session.drain();
        self.session.save(&text);
        std::thread::sleep(SETTLED);
        self.session.drain();
    }
}

/// Whether any process of the group still runs.
fn running(group: i32) -> bool {
    std::fs::read_dir("/proc")
        .unwrap()
        .filter_map(|e| std::fs::read_to_string(e.ok()?.path().join("stat")).ok())
        .any(|stat| {
            let mut fields = stat.rsplit(')').next().unwrap().split_whitespace();
            let state = fields.next();
            state != Some("Z") && fields.nth(1) == Some(group.to_string().as_str())
        })
}

fn gone(group: i32) {
    let until = Instant::now() + Duration::from_secs(5);
    while running(group) {
        assert!(Instant::now() < until, "{group} was left behind");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_script_runs_once_for_all_monitors_and_stops_with_its_item() {
    let mut rig = Rig::start("once", "");
    global(&mut rig.session.peer, REGISTRY, 20, "wl_output", 4);
    let bound = rig.session.drain();
    let output = bound.iter().find(|r| r.0 == REGISTRY && r.2[0] == 20);
    let output = *output.expect("not bound").2.last().unwrap();
    rig.session.describe(output, "TEST-2", "Second");
    std::thread::sleep(SETTLED);
    rig.session.drain();
    assert_eq!(rig.groups().len(), 1);
    let first = rig.groups()[0];
    assert!(running(first));

    // The same script elsewhere on the bar, and another look: it keeps running.
    rig.save("\"clock\", \"script:a\"", "color = \"#ff0000\"");
    assert_eq!(rig.groups().len(), 1);
    assert!(running(first));

    // Another command: the old one goes, the new one starts.
    rig.save("\"script:a\"", "max_length = 10\ninterval = 100");
    rig.wait_for(2);
    gone(first);
    let second = rig.groups()[1];

    rig.save("\"clock\"", "interval = 100");
    gone(second);
    rig.session.end();
}

#[test]
fn a_click_runs_its_command() {
    let mut rig = Rig::start("click", "command = \"true\"");
    let dir = rig.dir.0.to_str().unwrap().to_owned();
    rig.save(
        "\"script:a\"",
        &format!("command = \"touch '{dir}/clicked'\""),
    );
    rig.session.over_y(5);
    rig.session.button(LEFT, true);
    rig.session.button(LEFT, false);
    rig.session.drain();
    let until = Instant::now() + Duration::from_secs(5);
    while !rig.dir.0.join("clicked").exists() {
        assert!(Instant::now() < until, "not run");
        std::thread::sleep(Duration::from_millis(10));
    }
    rig.session.end();
}

#[test]
fn nothing_is_left_when_the_bar_is_asked_to_end() {
    let rig = Rig::start("term", "");
    let group = rig.groups()[0];
    rig.session.bar.signal("TERM");
    gone(group);
}

#[test]
fn nothing_is_left_when_the_bar_is_killed() {
    let rig = Rig::start("kill", "");
    let group = rig.groups()[0];
    // The bar itself, which has no chance to do anything; it comes back.
    let pid = rig.session.bar.pid().to_string();
    let status = Command::new("kill").args(["-s", "KILL", &pid]).status();
    assert!(status.unwrap().success());
    gone(group);
}
