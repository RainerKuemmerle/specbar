//! The workspace indicator against a compositor played by hand: clicks, a wheel faster than the
//! compositor, changes of the list, and the marks from a labwc IPC played by hand.

mod common;

use std::os::unix::net::UnixListener;

use common::ipc::*;
use common::session::*;
use common::{Fake, event};

// Requests of the workspace manager and of a workspace handle.
const COMMIT: u16 = 0;
const SWITCH: u16 = 1;

const NAMES: [&str; 3] = ["1", "web", "3"];

/// The middle of cell `n` of a left bar with only the indicator: 4 px of border and padding,
/// cells of 20 px, 1 apart.
fn cell(n: u32) -> u32 {
    14 + 21 * n
}

struct Setup {
    s: Session,
    workspaces: Vec<u32>,
}

impl Setup {
    /// Without an IPC.
    fn new() -> Self {
        let popups = Popups {
            config: "[panel]\nitems = [\"workspaces\"]\n",
            version: None,
        };
        // The window list is offered, and not asked for.
        let mut s = Session::start_all(true, true, None, Fake::new(), popups);
        let workspaces = s.workspaces(&NAMES);
        s.drain();
        Self { s, workspaces }
    }

    fn click(&mut self, y: u32, button: u32) -> Vec<(u32, u16)> {
        self.s.drain();
        self.s.over_y(y);
        self.s.button(button, true);
        self.s.button(button, false);
        self.s.asked()
    }

    /// The requests that switch to workspace `n`.
    fn switch(&self, n: usize) -> [(u32, u16); 2] {
        [
            (self.workspaces[n], SWITCH),
            (self.s.workspace_manager, COMMIT),
        ]
    }

    /// The compositor says that workspace `n` is the current one.
    fn current(&mut self, n: usize) {
        for (i, handle) in self.workspaces.iter().enumerate() {
            event(&mut self.s.peer, *handle, 3, &[u32::from(i == n)]);
        }
        event(&mut self.s.peer, self.s.workspace_manager, 2, &[]);
    }
}

#[test]
fn a_click_switches_without_any_ipc() {
    let mut t = Setup::new();
    assert_eq!(t.click(cell(1), LEFT), t.switch(1));
    assert_eq!(t.click(cell(2), LEFT), t.switch(2));
    assert_eq!(t.click(cell(1), RIGHT), []);
    assert_eq!(t.click(cell(1), MIDDLE), []);
    // the padding, and the bar below the cells
    assert_eq!(t.click(1, LEFT), []);
    assert_eq!(t.click(200, LEFT), []);
    t.s.end();
}

#[test]
fn the_wheel_outruns_the_compositor_and_stops_at_the_ends() {
    let mut t = Setup::new();
    // already the first
    assert_eq!(t.s.wheel_at(cell(0), -1), []);
    // two notches before any answer
    assert_eq!(t.s.wheel_at(cell(0), 1), t.switch(1));
    assert_eq!(t.s.wheel_at(cell(0), 1), t.switch(2));
    // the answer to the first takes nothing back
    t.current(1);
    assert_eq!(t.s.wheel_at(cell(0), 1), []);
    t.current(2);
    // two notches at once are one request, and between the cells the wheel works too
    assert_eq!(t.s.wheel_at(1, -2), t.switch(0));
    assert_eq!(t.s.wheel_at(1, -5), []);
    // switched by the keyboard meanwhile: counted from there
    t.current(1);
    assert_eq!(t.s.wheel_at(cell(0), 1), t.switch(2));
    t.s.end();
}

#[test]
fn a_request_without_an_answer_is_forgotten_when_the_pointer_leaves() {
    let mut t = Setup::new();
    assert_eq!(t.s.wheel_at(cell(0), 1), t.switch(1));
    let surface = t.s.surface;
    t.s.pointer(1, &[3, surface]);
    t.s.frame();
    assert_eq!(t.s.wheel_at(cell(0), 1), t.switch(1));
    t.s.end();
}

#[test]
fn the_cells_follow_the_list() {
    let mut t = Setup::new();
    let manager = t.s.workspace_manager;
    // a new name shows the number still: nothing to draw
    t.s.text(t.workspaces[1], 1, b"mail");
    event(&mut t.s.peer, manager, 2, &[]);
    assert_eq!(t.s.commits(), 0);
    t.current(2);
    assert_eq!(t.s.commits(), 1);
    // the last one goes
    event(&mut t.s.peer, t.workspaces[2], 5, &[]);
    event(&mut t.s.peer, manager, 2, &[]);
    assert_eq!(t.click(cell(2), LEFT), []);
    assert_eq!(t.click(cell(1), LEFT), t.switch(1));
    // and one comes
    let new = SERVER + t.s.handles;
    event(&mut t.s.peer, manager, 1, &[new]);
    t.s.text(new, 1, b"new");
    event(&mut t.s.peer, manager, 2, &[]);
    assert_eq!(t.click(cell(2), LEFT), [(new, SWITCH), (manager, COMMIT)]);
    // without the protocol's manager there is nothing left
    event(&mut t.s.peer, manager, 3, &[]);
    assert_eq!(t.click(cell(0), LEFT), []);
    t.s.end();
}

#[test]
fn windows_mark_their_workspace() {
    let fake = Fake::new();
    let path = fake.file("ipc");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let popups = Popups {
        config: "[panel]\nitems = [\"workspaces\"]\n[workspaces]\nmark_occupied = true\n",
        version: None,
    };
    let mut s = Session::start_all(true, true, Some(&path), fake, popups);
    let mut ipc = Ipc {
        listener,
        peer: None,
        pid: s.bar.0.id(),
    };
    s.workspaces(&NAMES);
    s.drain();
    ipc.accept();
    ipc.send(2, OK);
    while ipc.asked() > 0 {
        ipc.reply(&NAMES, &[]);
        s.drain();
    }
    // Opens a window that the IPC puts there; the number of redraws.
    let mut open = |workspace, sticky| {
        let handle = s.open("a", &[]);
        assert_eq!(s.commits(), 0, "not placed yet");
        assert_eq!(ipc.asked(), 1);
        ipc.reply(&NAMES, &[(handle, workspace, sticky)]);
        (handle, s.commits())
    };
    let (handle, redrawn) = open(1, false);
    assert_eq!(redrawn, 1);
    // losing the IPC takes the mark away, and nothing else
    drop(ipc.peer.take());
    assert_eq!(s.commits(), 1);
    event(&mut s.peer, handle, 6, &[]);
    assert_eq!(s.commits(), 0);
    s.bar.signal("TERM");
    let (status, output) = s.bar.exit();
    assert_eq!(status, Some(0), "{output}");
    assert!(output.contains("; not marking workspaces"), "{output}");
}

#[test]
fn without_marks_the_ipc_is_left_alone() {
    let fake = Fake::new();
    let path = fake.file("ipc");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let popups = Popups {
        config: "[panel]\nitems = [\"workspaces\"]\n",
        version: None,
    };
    let mut s = Session::start_all(true, true, Some(&path), fake, popups);
    s.workspaces(&NAMES);
    s.drain();
    assert!(listener.accept().is_err(), "connected");
    s.end();
}
