//! The keyboard layout's item in a running bar, with a compositor and an IPC played by hand. The
//! compositor sees no text: that the item is there shows in what a click on it sends.

mod common;

use std::os::unix::net::UnixListener;

use common::Fake;
use common::ipc::{Ipc, OK};
use common::session::{LEFT, Popups, RIGHT, Session};

const RUN_COMMAND: u32 = 0;
const SUBSCRIBE: u32 = 2;
const GET_TREE: u32 = 4;
const GET_INPUTS: u32 = 100;
const EVENT_INPUT: u32 = 0x8000_0015;

const REFUSED: &str = r#"{"success": false}"#;
const DONE: &str = r#"[ { "success": true } ]"#;
const ALONE: &str = "[panel]\nitems = [\"keyboard-layout\"]\n";

fn keyboard(names: &[&str], active: usize) -> String {
    let names: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    format!(
        r#"{{"type":"keyboard","xkb_layout_names":[{}],"xkb_active_layout_index":{active}}}"#,
        names.join(",")
    )
}

const BOTH: [&str; 2] = ["EurKEY (US)", "German"];
const NOTHING: [String; 0] = [];

struct Rig {
    s: Session,
    ipc: Ipc,
}

impl Rig {
    /// A bar with this configuration that has connected to the IPC and said nothing yet.
    fn start(config: &str, version: Option<u32>) -> Self {
        let fake = Fake::new();
        let path = fake.file("ipc.sock");
        let listener = UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let popups = Popups { config, version };
        let s = Session::start_all(false, false, Some(&path), fake, popups);
        let pid = s.bar.pid();
        let mut ipc = Ipc {
            listener,
            peer: None,
            pid,
        };
        ipc.accept();
        Self { s, ipc }
    }

    /// The same, told of these layouts.
    fn told(config: &str, version: Option<u32>, names: &[&str]) -> Self {
        let mut rig = Self::start(config, version);
        rig.tell(&format!("[{}]", keyboard(names, 0)));
        rig
    }

    fn tell(&mut self, inputs: &str) {
        assert_eq!(self.ipc.message(), (SUBSCRIBE, r#"["input"]"#.to_owned()));
        self.ipc.send(SUBSCRIBE, OK);
        assert_eq!(self.ipc.message(), (RUN_COMMAND, command("999")));
        self.ipc.send(RUN_COMMAND, DONE);
        assert_eq!(self.ipc.message().0, GET_INPUTS);
        self.ipc.send(GET_INPUTS, inputs);
        self.s.drain();
    }

    fn event(&mut self, names: &[&str], active: usize) {
        let event = format!(
            r#"{{"change":"xkb_layout","input":{}}}"#,
            keyboard(names, active)
        );
        self.ipc.send(EVENT_INPUT, &event);
    }

    /// What a click near the top of the bar sends, and answers it.
    fn click(&mut self, button: u32) -> Vec<String> {
        self.s.drain();
        self.s.over_y(5);
        self.s.button(button, true);
        self.s.button(button, false);
        self.commands()
    }

    fn commands(&mut self) -> Vec<String> {
        self.s.drain();
        let sent = self.ipc.sent();
        sent.into_iter()
            .map(|(kind, command)| {
                assert_eq!(kind, RUN_COMMAND, "{command}");
                self.ipc.send(RUN_COMMAND, DONE);
                command
            })
            .collect()
    }

    fn wheel(&mut self, notches: i32) -> Vec<String> {
        self.s.wheel_at(5, notches);
        self.commands()
    }
}

fn command(to: &str) -> String {
    format!("input type:keyboard xkb_switch_layout {to}")
}

#[test]
fn a_click_and_the_wheel_switch() {
    let mut rig = Rig::told(ALONE, None, &BOTH);
    assert_eq!(rig.click(LEFT), [command("next")]);
    assert_eq!(rig.click(RIGHT), NOTHING);
    assert_eq!(rig.wheel(1), [command("next")]);
    assert_eq!(rig.wheel(-1), [command("prev")]);
    rig.s.end();
}

#[test]
fn a_fast_wheel_does_not_pile_up_commands() {
    let mut rig = Rig::told(ALONE, None, &BOTH);
    let notch = |s: &mut Session| {
        s.pointer(9, &[0, 120]);
        s.pointer(4, &[0, 0, 15 * 256]);
        s.frame();
    };
    rig.s.drain();
    rig.s.over_y(5);
    notch(&mut rig.s);
    rig.s.drain();
    assert_eq!(rig.ipc.sent(), [(RUN_COMMAND, command("next"))]);
    // Unanswered, nothing more is sent however much the wheel turns.
    for _ in 0..30 {
        notch(&mut rig.s);
    }
    rig.s.drain();
    assert_eq!(rig.ipc.sent(), []);
    // One step has waited for the answer.
    rig.ipc.send(RUN_COMMAND, DONE);
    assert_eq!(rig.commands(), [command("next")]);
    assert_eq!(rig.commands(), NOTHING);
    rig.s.end();
}

#[test]
fn nothing_is_shown_without_a_second_layout() {
    for inputs in [
        "[]".to_owned(),
        format!("[{}]", keyboard(&["German"], 0)),
        format!("[{}]", keyboard(&BOTH, 2)),
    ] {
        let mut rig = Rig::start(ALONE, None);
        rig.tell(&inputs);
        assert_eq!(rig.click(LEFT), NOTHING, "{inputs}");
        rig.s.end();
    }
}

#[test]
fn events_show_hide_and_redraw_only_on_a_change() {
    let mut rig = Rig::told(ALONE, None, &["German"]);
    rig.event(&BOTH, 0);
    assert!(rig.s.commits() > 0, "not shown");
    assert_eq!(rig.click(LEFT), [command("next")]);
    // The pointer is on it by now.
    rig.s.drain();
    rig.event(&BOTH, 1);
    assert!(rig.s.commits() > 0, "not redrawn");
    rig.event(&BOTH, 1);
    assert_eq!(rig.s.commits(), 0);
    rig.event(&["German"], 0);
    assert!(rig.s.commits() > 0, "not hidden");
    assert_eq!(rig.click(LEFT), NOTHING);
    rig.s.end();
}

#[test]
fn the_tooltip_is_up_while_there_is_an_item() {
    let mut rig = Rig::told(ALONE, Some(3), &BOTH);
    let created = |rig: &mut Rig| {
        rig.s.over_y(5);
        std::thread::sleep(std::time::Duration::from_millis(900));
        let asked = rig.s.drain();
        let wm_base = rig.s.wm_base;
        // `xdg_wm_base.create_positioner`
        asked.iter().any(|r| (r.0, r.1) == (wm_base, 1))
    };
    assert!(created(&mut rig));
    rig.s.end();

    let off = format!("{ALONE}[keyboard_layout]\ntooltip = false\n");
    let mut rig = Rig::told(&off, Some(3), &BOTH);
    assert!(!created(&mut rig));
    rig.s.end();
}

#[test]
fn a_lost_connection_hides_it_and_the_next_one_shows_it() {
    let mut rig = Rig::told(ALONE, None, &BOTH);
    rig.ipc.peer = None;
    assert_eq!(rig.s.drain().iter().filter(|r| r.1 == 6).count(), 1);
    rig.ipc.accept();
    rig.tell(&format!("[{}]", keyboard(&BOTH, 1)));
    assert_eq!(rig.click(LEFT), [command("next")]);
    let output = rig.s.finish();
    assert!(
        output.contains("not showing the keyboard layout"),
        "{output}"
    );
}

#[test]
fn a_compositor_without_it_keeps_the_window_list() {
    let config = "[panel]\nitems = [\"keyboard-layout\", \"taskbar\"]\n";
    let mut rig = Rig::start(config, None);
    for (kind, payload) in [
        (SUBSCRIBE, r#"["window"]"#),
        (SUBSCRIBE, r#"["input"]"#),
        (GET_TREE, ""),
    ] {
        assert_eq!(rig.ipc.message(), (kind, payload.to_owned()));
    }
    rig.ipc.send(SUBSCRIBE, OK);
    rig.ipc.send(SUBSCRIBE, REFUSED);
    rig.ipc.reply(&["1"], &[]);
    assert_eq!(rig.click(LEFT), NOTHING);
    // The same connection still says when to read the tree.
    rig.ipc.send(0x8000_0003, "{}");
    assert_eq!(rig.ipc.message().0, GET_TREE);
    let output = rig.s.finish();
    assert_eq!(output.matches("no keyboard layouts").count(), 1, "{output}");
}

#[test]
fn a_reload_takes_the_item_and_its_subscription() {
    let mut rig = Rig::told(ALONE, None, &BOTH);
    rig.s.save("[panel]\nitems = [\"clock\"]\n");
    std::thread::sleep(std::time::Duration::from_millis(700));
    rig.s.drain();
    // The connection is closed: nothing wants it.
    let mut byte = [0; 1];
    assert_eq!(std::io::Read::read(rig.ipc.peer(), &mut byte).unwrap(), 0);
    rig.s.save(ALONE);
    rig.ipc.accept();
    rig.tell(&format!("[{}]", keyboard(&BOTH, 0)));
    assert_eq!(rig.click(LEFT), [command("next")]);
    rig.s.end();
}
