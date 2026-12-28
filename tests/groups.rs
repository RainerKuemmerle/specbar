//! Items that share a box, on a running bar with a compositor played by hand: what the pointer
//! does to a member is what it does to the item outside, and what a member needs is started.

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::session::{LEFT, Popups, REGISTRY, Request, Session};
use common::{Fake, global};

/// Of `xdg_wm_base` and `xdg_positioner`.
const CREATE_POSITIONER: u16 = 1;
const SET_ANCHOR_RECT: u16 = 2;

/// The words of the file, once it has `count` of them.
fn words(file: &Path, count: usize) -> Vec<String> {
    let read = || -> Vec<String> {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        text.split_whitespace().map(str::to_owned).collect()
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while read().len() < count {
        assert!(Instant::now() < deadline, "only {:?}", read());
        std::thread::sleep(Duration::from_millis(5));
    }
    read()
}

struct Rig {
    fake: Fake,
    log: std::path::PathBuf,
}

impl Rig {
    fn new() -> Self {
        let mut fake = Fake::new();
        fake.set_env("PATH", "/usr/bin:/bin");
        let log = fake.file("commands");
        Self { fake, log }
    }

    /// `script:s`, `button:x` and `clock`, all of which write a word when used.
    fn tables(&self) -> String {
        let echo = |word: &str| format!("'echo {word} >> {}'", self.log.display());
        format!(
            "[script.s]\nexec = {}\nicon = \"nothing\"\ncommand = {}\nscroll_up_command = {}\n\
             tooltip = \"script\"\n\
             [button.x]\nglyph = \"x\"\ncommand = {}\ntooltip = \"button\"\n\
             [clock]\ncommand = {}\nbackground = \"box\"\n\
             lines = [{{ format = \"%S\", font = \"Sans 8\" }}]\n",
            echo("ran"),
            echo("script"),
            echo("up"),
            echo("button"),
            echo("clock"),
        )
    }
}

fn click(session: &mut Session, y: u32) {
    session.over_y(y);
    session.button(LEFT, true);
    session.button(LEFT, false);
}

/// Where the popups that were asked for are anchored: `y` and height.
fn anchors(session: &Session, requests: &[Request]) -> Vec<(u32, u32)> {
    let positioners = requests
        .iter()
        .filter(|r| (r.0, r.1) == (session.wm_base, CREATE_POSITIONER))
        .map(|r| r.2[0]);
    positioners
        .flat_map(|id| {
            requests
                .iter()
                .filter(move |r| (r.0, r.1) == (id, SET_ANCHOR_RECT))
                .map(|r| (r.2[1], r.2[3]))
        })
        .collect()
}

// The bar is 42 wide. A group's border and padding leave its first member at 2: the script, 22
// long with its icon of 20 and padding of 1. After a spacing of 2 the box of buttons is at 26, its
// cell of 24 behind 5 of padding, and the clock at 62.
const SCRIPT: u32 = 12;
const BUTTON: u32 = 43;
const CLOCK: u32 = 66;

#[test]
fn members_are_clicked_hovered_and_scrolled_as_outside_a_group() {
    let rig = Rig::new();
    let log = rig.log.clone();
    let group = "[panel]\nitems = [\"group:a\"]\n\
                 [group.a]\nitems = [\"script:s\", \"button:x\", \"clock\"]\n";
    let config = format!("{group}{}", rig.tables());
    let popups = Popups {
        config: &config,
        version: Some(3),
    };
    let mut session = Session::start_all(false, false, None, rig.fake, popups);
    // The script and the clock are only in the group, and both are alive.
    let mut said = words(&log, 1);
    assert_eq!(said, ["ran"]);
    session.drain();
    std::thread::sleep(Duration::from_millis(2100));
    assert!(session.commits() >= 1, "the clock does not tick");

    // A click of the script's runs its command and the script again, in no order.
    let count = |said: &[String], word: &str| said.iter().filter(|w| *w == word).count();
    for (y, word, total) in [
        (SCRIPT, "script", 3),
        (BUTTON, "button", 4),
        (CLOCK, "clock", 5),
    ] {
        click(&mut session, y);
        said = words(&log, total);
        assert_eq!(count(&said, word), 1, "{said:?}");
    }
    session.wheel_at(SCRIPT, -1);
    said = words(&log, 7);
    assert_eq!(count(&said, "up"), 1, "{said:?}");
    assert_eq!(count(&said, "ran"), 3, "{said:?}");

    // Between two members and in the group's padding there is nothing.
    for y in [1, 25, 28] {
        click(&mut session, y);
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(words(&log, said.len()), said);

    // A tooltip is beside its member.
    session.drain();
    session.over_y(BUTTON);
    std::thread::sleep(Duration::from_millis(400));
    let asked = session.drain();
    assert_eq!(anchors(&session, &asked), [(31, 24)], "{asked:?}");
    session.end();
}

#[test]
fn a_reload_moves_the_members_and_takes_the_group_away() {
    let rig = Rig::new();
    let log = rig.log.clone();
    let tables = rig.tables();
    let with = |top: &str| format!("{top}{tables}");
    let first = with(
        "[panel]\nitems = [\"group:a\"]\n\
                      [group.a]\nitems = [\"button:x\", \"clock\"]\n",
    );
    let popups = Popups {
        config: &first,
        version: None,
    };
    let mut session = Session::start_all(false, false, None, rig.fake, popups);
    let reload = |session: &mut Session, config: &str| {
        session.drain();
        session.save(config);
        std::thread::sleep(Duration::from_millis(500));
        session.drain();
    };
    click(&mut session, 19);
    assert_eq!(words(&log, 1), ["button"]);
    // Renamed and turned round: the clock is first.
    let turned = with(
        "[panel]\nitems = [\"group:b\"]\n\
                       [group.b]\nitems = [\"clock\", \"button:x\"]\n",
    );
    reload(&mut session, &turned);
    click(&mut session, 6);
    assert_eq!(words(&log, 2), ["button", "clock"]);
    // Gone: the button's box is at the top, with its own padding and border.
    reload(
        &mut session,
        &with("[panel]\nitems = [\"button:x\", \"clock\"]\n"),
    );
    click(&mut session, 19);
    assert_eq!(words(&log, 3), ["button", "clock", "button"]);
    reload(&mut session, &first);
    click(&mut session, 19);
    assert_eq!(words(&log, 4), ["button", "clock", "button", "button"]);
    session.end();
}

/// The object that was bound for the global of this name.
fn bound(requests: &[Request], name: u32) -> u32 {
    let bind = requests
        .iter()
        .find(|r| (r.0, r.1) == (REGISTRY, 0) && r.2[0] == name);
    *bind.expect("not bound").2.last().unwrap()
}

#[test]
fn a_script_in_a_group_of_a_monitor_runs_once_the_monitor_is_there() {
    let rig = Rig::new();
    let log = rig.log.clone();
    let config = format!(
        "[panel]\nitems = [\"group:a\"]\n[group.a]\nitems = [\"button:x\"]\n\
         [group.b]\nitems = [\"script:s\"]\n\
         [[monitor]]\nname = \"TEST-2\"\nsize = 60\nitems = [\"group:b\", \"group:a\"]\n{}",
        rig.tables()
    );
    let popups = Popups {
        config: &config,
        version: None,
    };
    let mut session = Session::start_all(false, false, None, rig.fake, popups);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!log.exists(), "no bar shows the script");
    global(&mut session.peer, REGISTRY, 20, "wl_output", 4);
    let output = bound(&session.drain(), 20);
    session.describe(output, "TEST-2", "Another (TEST-2)");
    // The bar has to be configured before it shows anything.
    let asked = session.drain();
    let layer = asked
        .iter()
        .find(|r| r.1 == 0 && r.2.len() > 3 && r.2[2] == output && r.2[3] == 2)
        .expect("no bar")
        .2[0];
    common::event(&mut session.peer, layer, 0, &[2, 60, 800]);
    session.drain();
    assert_eq!(words(&log, 1), ["ran"]);
    session.end();
}
