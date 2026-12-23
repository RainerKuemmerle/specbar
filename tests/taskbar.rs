//! The taskbar against a compositor played by hand: what the bar asks of windows, windows that
//! vanish midway, odd event orders and the end of the window list.

mod common;

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use common::{Bar, Fake, event, global, request};

const REGISTRY: u32 = 2;
const START: u32 = 3;
const MANAGER_NAME: &str = "zwlr_foreign_toplevel_manager_v1";
/// Object ids of the compositor's side start here.
const SERVER: u32 = 0xff00_0000;
/// The bar is 42 x 300; the box of the taskbar has a 1 px border and cells of 34 px, 1 apart.
const HEIGHT: u32 = 300;
const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
const MIDDLE: u32 = 0x112;

// Requests of a toplevel handle.
const SET_MAXIMIZED: u16 = 0;
const UNSET_MAXIMIZED: u16 = 1;
const SET_MINIMIZED: u16 = 2;
const UNSET_MINIMIZED: u16 = 3;
const ACTIVATE: u16 = 4;
const CLOSE: u16 = 5;
const SET_RECTANGLE: u16 = 6;
const DESTROY: u16 = 7;

// The words of the `state` event.
const MINIMIZED: u32 = 1;
const ACTIVATED: u32 = 2;
const MAXIMIZED: u32 = 0;

/// A request: object, opcode and arguments.
type Request = (u32, u16, Vec<u32>);

struct Session {
    bar: Bar,
    peer: UnixStream,
    _fake: Fake,
    surface: u32,
    pointer: u32,
    seat: u32,
    manager: u32,
    /// Buffers attached to the bar, to be released.
    buffers: Vec<u32>,
    /// Handles announced so far.
    handles: u32,
}

/// The `version` and new id of a `wl_registry.bind`.
fn bound(words: &[u32]) -> (u32, u32) {
    (words[0], words[words.len() - 1])
}

fn string(words: &mut Vec<u32>, bytes: &[u8]) {
    words.push(bytes.len() as u32);
    let mut bytes = bytes.to_vec();
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    words.extend(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_ne_bytes(*w)),
    );
}

impl Session {
    /// A bar with only a taskbar, configured and drawn once. Without `manager`, the compositor
    /// does not offer the window list.
    fn start(manager: bool) -> Self {
        let fake = Fake::new();
        let config = fake.socket().with_file_name("config.toml");
        std::fs::write(&config, "[panel]\nitems = [\"taskbar\"]\n").unwrap();
        let (bar, mut peer) = fake.connected_with(&["-c", config.to_str().unwrap()]);

        let mut globals = vec![
            ("wl_compositor", 4),
            ("wl_shm", 1),
            ("zwlr_layer_shell_v1", 4),
            ("wl_seat", 8),
            ("wl_output", 4),
        ];
        if manager {
            globals.push((MANAGER_NAME, 3));
        }
        for (name, (interface, version)) in globals.iter().enumerate() {
            global(&mut peer, REGISTRY, name as u32 + 1, interface, *version);
        }
        event(&mut peer, START, 0, &[0]);

        let mut ids = vec![0; globals.len()];
        // The sync that START answers.
        request(&mut peer);
        for _ in 0..globals.len() {
            let (object, opcode, words) = request(&mut peer);
            assert_eq!((object, opcode), (REGISTRY, 0), "not a bind");
            let (name, id) = bound(&words);
            ids[name as usize - 1] = id;
        }
        let mut session = Self {
            bar,
            peer,
            _fake: fake,
            surface: 0,
            pointer: 0,
            seat: ids[3],
            manager: ids.get(5).copied().unwrap_or_default(),
            buffers: Vec::new(),
            handles: 0,
        };
        let (compositor, layer_shell) = (ids[0], ids[2]);
        event(&mut session.peer, session.seat, 0, &[1]);
        let (mut layer, mut committed) = (0, false);
        // The new surface is committed without a buffer, to be configured.
        while !committed || session.pointer == 0 {
            let (object, opcode, words) = request(&mut session.peer);
            if (object, opcode) == (compositor, 0) {
                session.surface = words[0];
            } else if (object, opcode) == (layer_shell, 0) {
                layer = words[0];
            } else if (object, opcode) == (session.seat, 0) {
                session.pointer = words[0];
            }
            committed |= (object, opcode) == (session.surface, 6);
        }
        event(&mut session.peer, layer, 0, &[1, 42, HEIGHT]);
        session.until(session.surface, 6);
        session
    }

    fn read(&mut self) -> Request {
        let next = request(&mut self.peer);
        if (next.0, next.1) == (self.surface, 1) && next.2[0] != 0 {
            self.buffers.push(next.2[0]);
        }
        next
    }

    /// Reads up to the first request of this object and opcode.
    fn until(&mut self, object: u32, opcode: u16) {
        loop {
            let next = self.read();
            if (next.0, next.1) == (object, opcode) {
                return;
            }
        }
    }

    /// Everything asked for until the bar has been quiet for a while.
    fn drain(&mut self) -> Vec<Request> {
        let quiet = Duration::from_millis(200);
        self.peer.set_read_timeout(Some(quiet)).unwrap();
        let mut seen = Vec::new();
        while self.peer.peek_byte() {
            seen.push(self.read());
        }
        let long = Duration::from_secs(5);
        self.peer.set_read_timeout(Some(long)).unwrap();
        for buffer in self.buffers.drain(..) {
            event(&mut self.peer, buffer, 0, &[]);
        }
        seen
    }

    fn commits(&mut self) -> usize {
        let surface = self.surface;
        self.drain()
            .iter()
            .filter(|r| (r.0, r.1) == (surface, 6))
            .count()
    }

    /// Announces a window and returns its handle.
    fn open(&mut self, app_id: &str, states: &[u32]) -> u32 {
        let handle = SERVER + self.handles;
        self.handles += 1;
        event(&mut self.peer, self.manager, 0, &[handle]);
        self.text(handle, 1, app_id.as_bytes());
        self.state(handle, states);
        self.done(handle);
        handle
    }

    fn text(&mut self, handle: u32, opcode: u16, text: &[u8]) {
        let mut bytes = text.to_vec();
        bytes.push(0);
        let mut words = Vec::new();
        string(&mut words, &bytes);
        event(&mut self.peer, handle, opcode, &words);
    }

    fn state(&mut self, handle: u32, states: &[u32]) {
        let mut words = vec![4 * states.len() as u32];
        words.extend(states);
        event(&mut self.peer, handle, 4, &words);
    }

    fn done(&mut self, handle: u32) {
        event(&mut self.peer, handle, 5, &[]);
    }

    fn pointer(&mut self, opcode: u16, words: &[u32]) {
        event(&mut self.peer, self.pointer, opcode, words);
    }

    fn frame(&mut self) {
        self.pointer(5, &[]);
    }

    /// Onto the middle of the task at `position`.
    fn over(&mut self, position: u32) {
        let y = 18 + 35 * position;
        let surface = self.surface;
        self.pointer(0, &[1, surface, 21 << 8, y << 8]);
        self.frame();
    }

    fn button(&mut self, button: u32, pressed: bool) {
        self.pointer(3, &[2, 0, button, u32::from(pressed)]);
        self.frame();
    }

    /// Clicks, and returns what was asked of windows.
    fn click(&mut self, position: u32, button: u32) -> Vec<(u32, u16)> {
        self.drain();
        self.over(position);
        self.button(button, true);
        self.button(button, false);
        self.asked()
    }

    /// Notches of the wheel, down if positive.
    fn wheel(&mut self, position: u32, notches: i32) -> Vec<(u32, u16)> {
        self.drain();
        self.over(position);
        self.pointer(9, &[0, (120 * notches) as u32]);
        self.pointer(4, &[0, 0, (15 * notches * 256) as u32]);
        self.frame();
        self.asked()
    }

    fn asked(&mut self) -> Vec<(u32, u16)> {
        self.drain()
            .iter()
            .filter(|r| r.0 >= SERVER)
            .map(|r| (r.0, r.1))
            .collect()
    }

    /// Still running, and ends cleanly.
    fn end(self) {
        self.bar.signal("TERM");
        let (status, output) = self.bar.exit();
        assert_eq!(status, Some(0), "{output}");
        assert!(!output.contains("panic"), "{output}");
    }
}

trait PeekByte {
    /// Whether a byte arrives before the read timeout.
    fn peek_byte(&mut self) -> bool;
}

impl PeekByte for UnixStream {
    fn peek_byte(&mut self) -> bool {
        // MSG_PEEK through the safe interface of rustix.
        let mut byte = [0; 1];
        matches!(
            rustix::net::recv(self, &mut byte, rustix::net::RecvFlags::PEEK),
            Ok((1.., _))
        )
    }
}

#[test]
fn clicks_and_the_wheel_act_on_the_task_under_the_pointer() {
    let mut s = Session::start(true);
    let a = s.open("a", &[ACTIVATED]);
    let b = s.open("b", &[]);
    let c = s.open("c", &[MINIMIZED]);
    let d = s.open("d", &[MAXIMIZED]);

    // left: minimize the active one, after saying where its task is
    assert_eq!(s.click(0, LEFT), [(a, SET_RECTANGLE), (a, SET_MINIMIZED)]);
    assert_eq!(s.click(1, LEFT), [(b, ACTIVATE)]);
    assert_eq!(s.click(2, LEFT), [(c, UNSET_MINIMIZED), (c, ACTIVATE)]);
    assert_eq!(s.click(1, MIDDLE), [(b, CLOSE)]);
    assert_eq!(s.click(1, RIGHT), [(b, SET_MAXIMIZED)]);
    assert_eq!(s.click(3, RIGHT), [(d, UNSET_MAXIMIZED)]);

    // up shows and focuses, down minimizes, once per notch
    assert_eq!(s.wheel(1, -1), [(b, ACTIVATE)]);
    assert_eq!(s.wheel(1, 1), [(b, SET_RECTANGLE), (b, SET_MINIMIZED)]);
    // nothing for what already holds
    assert_eq!(s.wheel(0, -1), []);
    assert_eq!(s.wheel(2, 1), []);
    // below the tasks
    assert_eq!(s.click(5, LEFT), []);
    s.end();
}

#[test]
fn a_touchpad_needs_a_notch_of_travel() {
    let mut s = Session::start(true);
    let a = s.open("a", &[]);
    s.drain();
    s.over(0);
    let travel = |s: &mut Session, distance: i32| {
        s.pointer(4, &[0, 0, (distance * 256) as u32]);
        s.frame();
        s.asked()
    };
    assert_eq!(travel(&mut s, -7), []);
    assert_eq!(travel(&mut s, -7), []);
    assert_eq!(travel(&mut s, -7), [(a, ACTIVATE)]);
    s.end();
}

#[test]
fn a_window_that_vanishes_is_not_replaced_under_a_held_button() {
    let mut s = Session::start(true);
    let a = s.open("a", &[]);
    let b = s.open("b", &[]);
    s.drain();
    s.over(0);
    s.button(MIDDLE, true);
    // b slides into its place
    event(&mut s.peer, a, 6, &[]);
    assert_eq!(s.asked(), [(a, DESTROY)]);
    s.button(MIDDLE, false);
    assert_eq!(s.asked(), []);
    // and takes the next click, with no motion of the pointer
    s.button(MIDDLE, true);
    s.button(MIDDLE, false);
    assert_eq!(s.asked(), [(b, CLOSE)]);
    s.end();
}

#[test]
fn only_visible_changes_redraw() {
    let mut s = Session::start(true);
    let a = s.open("a", &[]);
    assert!(s.commits() > 0);
    for title in ["one", "two", "three"] {
        s.text(a, 0, title.as_bytes());
        s.done(a);
    }
    assert_eq!(s.commits(), 0, "a title");
    s.state(a, &[]);
    s.done(a);
    assert_eq!(s.commits(), 0, "the same state");
    s.state(a, &[ACTIVATED]);
    assert_eq!(s.commits(), 0, "before done");
    s.done(a);
    assert_eq!(s.commits(), 1);
    s.end();
}

#[test]
fn odd_orders_and_odd_data_are_survived() {
    let mut s = Session::start(true);
    // closed before its first done
    event(&mut s.peer, s.manager, 0, &[SERVER]);
    event(&mut s.peer, SERVER, 6, &[]);
    s.handles = 1;
    // events after closed
    s.text(SERVER, 0, b"late");
    s.done(SERVER);
    let a = s.open("a", &[]);
    // done twice, parents that are itself, gone or each other, strings that are not UTF-8
    s.done(a);
    event(&mut s.peer, a, 7, &[a]);
    s.done(a);
    event(&mut s.peer, a, 7, &[SERVER]);
    s.text(a, 0, &[0xff, 0xfe]);
    s.text(a, 1, &"long".repeat(500).into_bytes());
    s.state(a, &[7, 99, u32::MAX]);
    s.done(a);
    let b = s.open("b", &[]);
    event(&mut s.peer, a, 7, &[b]);
    s.done(a);
    event(&mut s.peer, b, 7, &[a]);
    s.done(b);
    // a loop of parents hides neither; b sorts before the long id
    assert_eq!(s.click(0, MIDDLE), [(b, CLOSE)]);
    assert_eq!(s.click(1, MIDDLE), [(a, CLOSE)]);
    // closed between press and release, with events still on the way
    s.over(0);
    s.button(LEFT, true);
    event(&mut s.peer, b, 6, &[]);
    s.button(LEFT, false);
    s.state(b, &[ACTIVATED]);
    s.done(b);
    assert_eq!(s.asked(), [(b, DESTROY)]);
    s.end();
}

#[test]
fn more_windows_than_are_listed() {
    let mut s = Session::start(true);
    let mut wire = Vec::new();
    for n in 0..300 {
        let handle = SERVER + n;
        for (object, opcode, argument) in [(s.manager, 0, Some(handle)), (handle, 5, None)] {
            let size = 8 + 4 * u32::from(argument.is_some());
            let header = [object, size << 16 | opcode];
            wire.extend(
                header
                    .into_iter()
                    .chain(argument)
                    .flat_map(u32::to_ne_bytes),
            );
        }
    }
    let mut writer = s.peer.try_clone().unwrap();
    let writing = std::thread::spawn(move || writer.write_all(&wire).unwrap());
    let destroyed = s
        .drain()
        .iter()
        .filter(|r| r.1 == DESTROY && r.0 >= SERVER)
        .count();
    writing.join().unwrap();
    assert_eq!(destroyed, 300 - 256);
    s.end();
}

#[test]
fn the_end_of_the_list_empties_the_taskbar() {
    let mut s = Session::start(true);
    let a = s.open("a", &[]);
    s.drain();
    event(&mut s.peer, s.manager, 1, &[]);
    let seen = s.drain();
    assert!(seen.iter().any(|r| (r.0, r.1) == (a, DESTROY)));
    assert!(
        seen.iter().any(|r| (r.0, r.1) == (s.surface, 6)),
        "not redrawn"
    );
    assert_eq!(s.click(0, LEFT), []);
    s.end();
}

#[test]
fn without_the_window_protocol_the_bar_runs_with_an_empty_taskbar() {
    let mut s = Session::start(false);
    assert_eq!(s.click(0, LEFT), []);
    assert_eq!(s.wheel(0, 1), []);
    s.end();
}
