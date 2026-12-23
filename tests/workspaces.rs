//! The taskbar with one box per workspace, against a compositor and a labwc IPC both played by
//! hand: placement, clicks in the boxes, and what happens when the IPC fails or disagrees.

mod common;

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

use common::session::*;
use common::{Fake, event};

const OK: &str = r#"{"success": true}"#;
// Requests of the workspace manager and of a workspace handle.
const COMMIT: u16 = 0;
const SWITCH: u16 = 1;

/// Rows of the three boxes of a bar of 300 px: 99, 99 and 98 px, 2 px apart.
const BOXES: [u32; 3] = [0, 101, 202];
/// The free space at the bottom of box `n`.
fn free(n: usize) -> u32 {
    BOXES[n] + 90
}
/// The middle of the task at `position` in box `n`.
fn cell(n: usize, position: u32) -> u32 {
    BOXES[n] + 18 + 35 * position
}

struct Ipc {
    listener: UnixListener,
    peer: Option<UnixStream>,
    /// The bar's process.
    pid: u32,
}

/// A window of the tree: its handle, its workspace and whether it is sticky.
type Listed = (u32, usize, bool);

impl Ipc {
    fn accept(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        let peer = loop {
            if let Ok((peer, _)) = self.listener.accept() {
                break peer;
            }
            assert!(Instant::now() < deadline, "no connection");
            std::thread::sleep(Duration::from_millis(5));
        };
        peer.set_nonblocking(false).unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        self.peer = Some(peer);
    }

    fn peer(&mut self) -> &mut UnixStream {
        self.peer.as_mut().unwrap()
    }

    fn send(&mut self, kind: u32, payload: &str) {
        let mut message = b"labwc-ipc".to_vec();
        message.extend((payload.len() as u32).to_ne_bytes());
        message.extend(kind.to_ne_bytes());
        message.extend(payload.as_bytes());
        self.peer().write_all(&message).unwrap();
    }

    /// The type of the next request.
    fn request(&mut self) -> u32 {
        let mut header = [0; 17];
        self.peer().read_exact(&mut header).unwrap();
        let length = u32::from_ne_bytes(header[9..13].try_into().unwrap());
        let mut payload = vec![0; length as usize];
        self.peer().read_exact(&mut payload).unwrap();
        u32::from_ne_bytes(header[13..].try_into().unwrap())
    }

    /// Reads the requests sent so far, and returns how many asked for the tree.
    fn asked(&mut self) -> usize {
        let mut trees = 0;
        loop {
            self.peer().set_nonblocking(true).unwrap();
            let more = self.peer().peek_more();
            self.peer().set_nonblocking(false).unwrap();
            if !more {
                return trees;
            }
            trees += usize::from(self.request() == 4);
        }
    }

    fn tree(&self, names: &[&str], windows: &[Listed]) -> String {
        let workspaces: Vec<String> = names
            .iter()
            .enumerate()
            .map(|(n, name)| {
                let windows: Vec<String> = windows
                    .iter()
                    .filter(|w| w.1 == n)
                    .map(|&(handle, _, sticky)| {
                        format!(
                            r#"{{"sticky":{sticky},"handles":[{{"pid":{},"id":{handle}}}]}}"#,
                            self.pid
                        )
                    })
                    .collect();
                format!(
                    r#"{{"name":"{name}","floating_nodes":[{}]}}"#,
                    windows.join(",")
                )
            })
            .collect();
        format!(r#"{{"nodes":[{{"nodes":[{}]}}]}}"#, workspaces.join(","))
    }

    fn reply(&mut self, names: &[&str], windows: &[Listed]) {
        let tree = self.tree(names, windows);
        self.send(4, &tree);
    }
}

trait PeekMore {
    fn peek_more(&self) -> bool;
}

impl PeekMore for UnixStream {
    fn peek_more(&self) -> bool {
        let mut byte = [0; 1];
        matches!(
            rustix::net::recv(self, &mut byte, rustix::net::RecvFlags::PEEK),
            Ok((1.., _))
        )
    }
}

const NAMES: [&str; 3] = ["1", "2", "3"];

/// A bar with three workspaces, the first one current, and its first tree not yet asked for.
struct Setup {
    s: Session,
    ipc: Ipc,
    workspaces: Vec<u32>,
    manager: u32,
}

impl Setup {
    fn new() -> Self {
        let fake = Fake::new();
        let path = fake.file("ipc");
        let listener = UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut s = Session::start_with(true, true, Some(&path), fake);
        let mut ipc = Ipc {
            listener,
            peer: None,
            pid: s.bar.0.id(),
        };
        let workspaces = s.workspaces(&NAMES);
        s.drain();
        ipc.accept();
        ipc.send(2, OK);
        // The first request may be from before the workspaces were known; then one follows.
        while ipc.asked() > 0 {
            ipc.reply(&NAMES, &[]);
            s.drain();
        }
        let manager = s.workspace_manager;
        Self {
            s,
            ipc,
            workspaces,
            manager,
        }
    }

    /// Answers the request that is waiting, and the one that may follow.
    fn place(&mut self, windows: &[Listed]) {
        self.s.drain();
        for _ in 0..2 {
            if self.ipc.asked() == 0 {
                break;
            }
            self.ipc.reply(&NAMES, windows);
            self.s.drain();
        }
    }

    /// Opens windows and places them.
    fn open(&mut self, windows: &[(&str, usize, bool)]) -> Vec<u32> {
        let listed: Vec<Listed> = windows
            .iter()
            .map(|&(app_id, workspace, sticky)| (self.s.open(app_id, &[]), workspace, sticky))
            .collect();
        self.place(&listed);
        listed.iter().map(|w| w.0).collect()
    }

    fn event_of_window(&mut self) {
        self.ipc.send(0x8000_0003, r#"{"change":"move"}"#);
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
        [(self.workspaces[n], SWITCH), (self.manager, COMMIT)]
    }
}

fn then(first: [(u32, u16); 2], rest: &[(u32, u16)]) -> Vec<(u32, u16)> {
    first.into_iter().chain(rest.iter().copied()).collect()
}

#[test]
fn windows_are_in_their_boxes_and_clicks_switch_as_in_tint2() {
    let mut t = Setup::new();
    let ids = t.open(&[("a", 0, false), ("b", 1, false), ("c", 2, false)]);
    let [a, b, c] = ids[..] else { panic!() };

    // the free space switches, with the left button only
    assert_eq!(t.click(free(1), LEFT), t.switch(1));
    assert_eq!(t.click(free(0), LEFT), t.switch(0));
    assert_eq!(t.click(free(1), RIGHT), []);
    assert_eq!(t.click(free(1), MIDDLE), []);
    assert_eq!(t.s.wheel_at(free(1), 1), []);

    // in the current box as in one list
    assert_eq!(t.click(cell(0, 0), LEFT), [(a, ACTIVATE)]);
    // in another, its workspace comes first; closing does not switch
    assert_eq!(
        t.click(cell(1, 0), LEFT),
        then(t.switch(1), &[(b, ACTIVATE)])
    );
    assert_eq!(
        t.click(cell(2, 0), RIGHT),
        then(t.switch(2), &[(c, SET_MAXIMIZED)])
    );
    assert_eq!(t.click(cell(2, 0), MIDDLE), [(c, CLOSE)]);
    assert_eq!(
        t.s.wheel_at(cell(1, 0), -1),
        then(t.switch(1), &[(b, ACTIVATE)])
    );
    assert_eq!(
        t.s.wheel_at(cell(1, 0), 1),
        then(t.switch(1), &[(b, SET_RECTANGLE), (b, SET_MINIMIZED)])
    );
    t.s.end();
}

#[test]
fn a_sticky_window_is_in_every_box() {
    let mut t = Setup::new();
    let ids = t.open(&[("s", 0, true)]);
    let s = ids[0];
    for n in 0..3 {
        assert_eq!(t.click(cell(n, 0), MIDDLE), [(s, CLOSE)], "box {n}");
    }
    // active, clicked in the box of another workspace: switched there, not minimized
    t.s.state(s, &[ACTIVATED]);
    t.s.done(s);
    assert_eq!(t.click(cell(2, 0), LEFT), t.switch(2));
    assert_eq!(
        t.click(cell(0, 0), LEFT),
        [(s, SET_RECTANGLE), (s, SET_MINIMIZED)]
    );
    // no longer sticky
    t.event_of_window();
    t.place(&[(s, 0, false)]);
    assert_eq!(t.click(cell(2, 0), MIDDLE), []);
    t.s.end();
}

#[test]
fn a_new_window_waits_for_the_answer_that_covers_it() {
    let mut t = Setup::new();
    let a = t.s.open("a", &[]);
    t.s.drain();
    assert_eq!(t.ipc.asked(), 1, "a new handle asks for the tree");
    for n in 0..3 {
        assert_eq!(t.click(cell(n, 0), MIDDLE), [], "box {n}");
    }
    t.ipc.reply(&NAMES, &[(a, 1, false)]);
    assert_eq!(t.click(cell(1, 0), MIDDLE), [(a, CLOSE)]);
    // one that the answer does not list goes to the current box
    let b = t.s.open("b", &[]);
    t.place(&[(a, 1, false)]);
    assert_eq!(t.click(cell(0, 0), MIDDLE), [(b, CLOSE)]);
    t.s.end();
}

#[test]
fn an_id_used_again_does_not_get_the_old_window_s_place() {
    let mut t = Setup::new();
    let ids = t.open(&[("old", 2, false)]);
    let handle = ids[0];
    // a tree is asked for, then the window goes and another gets its id
    t.event_of_window();
    t.s.drain();
    assert_eq!(t.ipc.asked(), 1);
    event(&mut t.s.peer, handle, 6, &[]);
    t.s.drain();
    t.s.open_at(handle, "new", &[]);
    t.s.drain();
    t.ipc.reply(&NAMES, &[(handle, 2, false)]);
    assert_eq!(t.click(cell(2, 0), MIDDLE), []);
    t.s.drain();
    assert_eq!(t.ipc.asked(), 1);
    t.ipc.reply(&NAMES, &[(handle, 1, false)]);
    assert_eq!(t.click(cell(1, 0), MIDDLE), [(handle, CLOSE)]);
    t.s.end();
}

#[test]
fn renamed_and_removed_workspaces_are_read_again() {
    let mut t = Setup::new();
    let ids = t.open(&[("a", 2, false)]);
    // the second is renamed: the tree is read again, and nothing moves meanwhile
    t.s.text(t.workspaces[1], 1, b"work");
    event(&mut t.s.peer, t.manager, 2, &[]);
    t.s.drain();
    assert_eq!(t.ipc.asked(), 1);
    assert_eq!(t.click(cell(2, 0), MIDDLE), [(ids[0], CLOSE)]);
    t.ipc.reply(&["1", "work", "3"], &[(ids[0], 1, false)]);
    assert_eq!(t.click(cell(1, 0), MIDDLE), [(ids[0], CLOSE)]);
    // a switch alone asks for nothing
    event(&mut t.s.peer, t.workspaces[0], 3, &[0]);
    event(&mut t.s.peer, t.workspaces[2], 3, &[1]);
    event(&mut t.s.peer, t.manager, 2, &[]);
    t.s.drain();
    assert_eq!(t.ipc.asked(), 0);
    // two are left, of 149 px each
    event(&mut t.s.peer, t.workspaces[0], 5, &[]);
    event(&mut t.s.peer, t.manager, 2, &[]);
    let seen = t.s.drain();
    assert!(seen.iter().any(|r| (r.0, r.1) == (t.workspaces[0], 0)));
    assert_eq!(t.ipc.asked(), 1);
    t.ipc.reply(&["work", "3"], &[(ids[0], 1, false)]);
    assert_eq!(t.click(151 + 18, MIDDLE), [(ids[0], CLOSE)]);
    // and no workspaces at all leave one list
    event(&mut t.s.peer, t.manager, 3, &[]);
    assert_eq!(t.click(18, MIDDLE), [(ids[0], CLOSE)]);
    t.s.end();
}

#[test]
fn without_the_ipc_there_is_one_list_and_boxes_return_with_it() {
    let mut t = Setup::new();
    let ids = t.open(&[("a", 1, false), ("b", 2, false)]);
    let [a, b] = ids[..] else { panic!() };
    for lost in ["not labwc-ipc", ""] {
        let mut peer = t.ipc.peer.take().unwrap();
        peer.write_all(lost.as_bytes()).unwrap();
        drop(peer);
        t.s.drain();
        // one list, nothing lost
        assert_eq!(t.click(18, MIDDLE), [(a, CLOSE)]);
        assert_eq!(t.click(53, MIDDLE), [(b, CLOSE)]);
        assert_eq!(t.click(cell(2, 0), MIDDLE), []);
        t.ipc.accept();
        assert_eq!(t.ipc.request(), 2);
        assert_eq!(t.ipc.request(), 4);
        // still one list until the tree is there
        assert_eq!(t.click(53, MIDDLE), [(b, CLOSE)]);
        t.ipc.send(2, OK);
        t.ipc.reply(&NAMES, &[(a, 1, false), (b, 2, false)]);
        assert_eq!(t.click(cell(2, 0), MIDDLE), [(b, CLOSE)]);
        assert_eq!(t.click(cell(1, 0), MIDDLE), [(a, CLOSE)]);
    }
    t.s.end();
}

#[test]
fn a_tree_that_knows_none_of_the_windows_leaves_one_list() {
    let mut t = Setup::new();
    t.ipc.pid += 1; // as seen from another process namespace
    let ids = t.open(&[("a", 1, false), ("b", 2, false)]);
    assert_eq!(t.click(18, MIDDLE), [(ids[0], CLOSE)]);
    assert_eq!(t.click(53, MIDDLE), [(ids[1], CLOSE)]);
    t.s.end();
}

#[test]
fn without_an_address_the_workspaces_are_not_asked_for() {
    let mut s = Session::start_with(true, true, None, Fake::new());
    let a = s.open("a", &[]);
    s.drain();
    assert_eq!(s.click(0, MIDDLE), [(a, CLOSE)]);
    s.end();
}

#[test]
fn an_address_nobody_listens_on_leaves_one_list() {
    let fake = Fake::new();
    let path = fake.file("nobody");
    let mut s = Session::start_with(true, true, Some(&path), fake);
    s.workspaces(&NAMES);
    let a = s.open("a", &[]);
    s.drain();
    assert_eq!(s.click(0, MIDDLE), [(a, CLOSE)]);
    s.end();
}
