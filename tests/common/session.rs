//! A session of the taskbar with a compositor played by hand.

use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use super::{Bar, Fake, event, global, request};

const WORKSPACES_NAME: &str = "ext_workspace_manager_v1";
pub const REGISTRY: u32 = 2;
pub const START: u32 = 3;
pub const MANAGER_NAME: &str = "zwlr_foreign_toplevel_manager_v1";
/// Object ids of the compositor's side start here.
pub const SERVER: u32 = 0xff00_0000;
/// The bar is 42 x 300; the box of the taskbar has a 1 px border and cells of 34 px, 1 apart.
pub const HEIGHT: u32 = 300;
pub const LEFT: u32 = 0x110;
pub const RIGHT: u32 = 0x111;
pub const MIDDLE: u32 = 0x112;

// Requests of a toplevel handle.
pub const SET_MAXIMIZED: u16 = 0;
pub const UNSET_MAXIMIZED: u16 = 1;
pub const SET_MINIMIZED: u16 = 2;
pub const UNSET_MINIMIZED: u16 = 3;
pub const ACTIVATE: u16 = 4;
pub const CLOSE: u16 = 5;
pub const SET_RECTANGLE: u16 = 6;
pub const DESTROY: u16 = 7;

// The words of the `state` event.
pub const MINIMIZED: u32 = 1;
pub const ACTIVATED: u32 = 2;
pub const MAXIMIZED: u32 = 0;

/// A request: object, opcode and arguments.
pub type Request = (u32, u16, Vec<u32>);

pub struct Session {
    pub bar: Bar,
    pub peer: UnixStream,
    pub fake: Fake,
    pub surface: u32,
    pub pointer: u32,
    pub seat: u32,
    /// Once the bar has asked for it.
    pub keyboard: u32,
    pub manager: u32,
    pub workspace_manager: u32,
    /// Buffers attached to the bar, to be released.
    pub buffers: Vec<u32>,
    /// Handles announced so far.
    pub handles: u32,
    /// The compositor's popup manager, if it offers one.
    pub wm_base: u32,
    pub compositor: u32,
    pub layer_shell: u32,
    pub layer_surface: u32,
    pub output_name: u32,
    pub output: u32,
    /// What the bar asked of its layer surface before it was first configured.
    pub setup: Vec<Request>,
    /// Surfaces of popups, whose buffers are released as the bar's are.
    pub popup_surfaces: Vec<u32>,
    /// While set, `wl_display.sync` is not answered, and its callbacks are kept here.
    pub held_syncs: Option<Vec<u32>>,
}

/// What a session with popups is started with.
pub struct Popups<'a> {
    pub config: &'a str,
    /// Of `xdg_wm_base`; `None` if it is not offered.
    pub version: Option<u32>,
}

/// The `version` and new id of a `wl_registry.bind`.
fn bound(words: &[u32]) -> (u32, u32) {
    (words[0], words[words.len() - 1])
}

pub fn string(words: &mut Vec<u32>, bytes: &[u8]) {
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
    pub fn start(manager: bool) -> Self {
        Self::start_with(manager, false, None, Fake::new())
    }

    /// With `workspaces`, the compositor offers them too; `ipc` is the bar's `LABWC_IPC_SOCK`,
    /// without which it does not ask for them.
    pub fn start_with(manager: bool, workspaces: bool, ipc: Option<&Path>, fake: Fake) -> Self {
        let popups = Popups {
            config: "[panel]\nitems = [\"taskbar\"]\n",
            version: None,
        };
        Self::start_all(manager, workspaces, ipc, fake, popups)
    }

    pub fn start_all(
        manager: bool,
        workspaces: bool,
        ipc: Option<&Path>,
        fake: Fake,
        popups: Popups<'_>,
    ) -> Self {
        let config = fake.file("config.toml");
        std::fs::write(&config, popups.config).unwrap();
        let env: Vec<_> = ipc.iter().map(|path| ("LABWC_IPC_SOCK", *path)).collect();
        let (bar, mut peer) = fake.connected_env(&["-c", config.to_str().unwrap()], &env);

        let mut globals = vec![
            ("wl_compositor", 4),
            ("wl_shm", 1),
            ("zwlr_layer_shell_v1", fake.layer_version),
            ("wl_seat", 8),
            ("wl_output", 4),
        ];
        if manager {
            globals.push((MANAGER_NAME, 3));
        }
        // Last, so that the names of the others stay.
        if workspaces {
            globals.push((WORKSPACES_NAME, 1));
        }
        let workspaces_at = globals.len() - 1;
        if let Some(version) = popups.version {
            globals.push(("xdg_wm_base", version));
        }
        for (name, (interface, version)) in globals.iter().enumerate() {
            global(&mut peer, REGISTRY, name as u32 + 1, interface, *version);
        }
        event(&mut peer, START, 0, &[0]);

        let mut ids = vec![0; globals.len()];
        // The sync that START answers.
        request(&mut peer);
        // The window list is for a taskbar or the marks, the workspaces for the IPC or the
        // indicator.
        let shows = |item: &str| popups.config.contains(&format!("\"{item}\""));
        let marks = popups.config.contains("mark_occupied = true") && ipc.is_some();
        let idle_manager = manager && !shows("taskbar") && !marks;
        let idle_workspaces = workspaces && ipc.is_none() && !shows("workspaces");
        let bound_count = globals.len() - usize::from(idle_manager) - usize::from(idle_workspaces);
        for _ in 0..bound_count {
            let (object, opcode, words) = request(&mut peer);
            assert_eq!((object, opcode), (REGISTRY, 0), "not a bind");
            let (name, id) = bound(&words);
            ids[name as usize - 1] = id;
        }
        let mut session = Self {
            bar,
            peer,
            fake,
            surface: 0,
            pointer: 0,
            seat: ids[3],
            keyboard: 0,
            manager: if manager { ids[5] } else { 0 },
            workspace_manager: if workspaces { ids[workspaces_at] } else { 0 },
            buffers: Vec::new(),
            handles: 0,
            wm_base: popups.version.map_or(0, |_| ids[globals.len() - 1]),
            compositor: ids[0],
            layer_shell: ids[2],
            layer_surface: 0,
            output_name: 5,
            output: ids[4],
            setup: Vec::new(),
            popup_surfaces: Vec::new(),
            held_syncs: None,
        };
        // A bar with `[[monitor]]` sections waits to be told what its output is.
        if popups.config.contains("[[monitor]]") {
            session.describe(session.output, "TEST-1", "Test Monitor 1 (TEST-1)");
        }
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
            if layer != 0 && object == layer {
                session.setup.push((object, opcode, words));
            }
        }
        session.layer_surface = layer;
        event(&mut session.peer, layer, 0, &[1, 42, HEIGHT]);
        session.until(session.surface, 6);
        session
    }

    /// `wl_output.name`, `.description` and `.done`.
    pub fn describe(&mut self, output: u32, name: &str, description: &str) {
        self.text(output, 4, name.as_bytes());
        self.text(output, 5, description.as_bytes());
        event(&mut self.peer, output, 2, &[]);
    }

    /// Saves the bar's configuration in place.
    pub fn save(&self, config: &str) {
        std::fs::write(self.fake.file("config.toml"), config).unwrap();
    }

    pub fn read(&mut self) -> Request {
        let next = request(&mut self.peer);
        let shows = next.0 == self.surface || self.popup_surfaces.contains(&next.0);
        if shows && next.1 == 1 && next.2[0] != 0 {
            self.buffers.push(next.2[0]);
        }
        if (next.0, next.1) == (self.seat, 1) {
            self.keyboard = next.2[0];
        }
        // `wl_display.sync`, which a popup's grab waits for, is answered at once.
        if (next.0, next.1) == (1, 0) {
            match &mut self.held_syncs {
                Some(held) => held.push(next.2[0]),
                None => event(&mut self.peer, next.2[0], 0, &[0]),
            }
        }
        next
    }

    /// Reads up to the first request of this object and opcode.
    pub fn until(&mut self, object: u32, opcode: u16) {
        loop {
            let next = self.read();
            if (next.0, next.1) == (object, opcode) {
                return;
            }
        }
    }

    /// Reads until the bar has handled all events so far, however long that takes on a busy
    /// machine. Requests are answered in order: a passing seat is bound, which shows that the
    /// events were read, and then released, which shows that what they led to was sent.
    fn settle(&mut self, seen: &mut Vec<Request>) {
        const PASSING: u32 = 1000;
        const RELEASE: u16 = 3;
        global(&mut self.peer, REGISTRY, PASSING, "wl_seat", 5);
        let seat = loop {
            let next = self.read();
            if (next.0, next.1) == (REGISTRY, 0) && next.2[0] == PASSING {
                break bound(&next.2).1;
            }
            seen.push(next);
        };
        event(&mut self.peer, REGISTRY, 1, &[PASSING]);
        loop {
            let next = self.read();
            if (next.0, next.1) == (seat, RELEASE) {
                break;
            }
            seen.push(next);
        }
    }

    /// Everything asked for until the bar has handled all events and been quiet for a while.
    pub fn drain(&mut self) -> Vec<Request> {
        let mut seen = Vec::new();
        self.settle(&mut seen);
        let quiet = Duration::from_millis(200);
        self.peer.set_read_timeout(Some(quiet)).unwrap();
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

    pub fn commits(&mut self) -> usize {
        let surface = self.surface;
        self.drain()
            .iter()
            .filter(|r| (r.0, r.1) == (surface, 6))
            .count()
    }

    /// Announces workspaces with these names, the first one active, and returns their handles.
    pub fn workspaces(&mut self, names: &[&str]) -> Vec<u32> {
        let manager = self.workspace_manager;
        let handles: Vec<u32> = names
            .iter()
            .enumerate()
            .map(|(n, name)| {
                let handle = SERVER + self.handles;
                self.handles += 1;
                event(&mut self.peer, manager, 1, &[handle]);
                self.text(handle, 1, name.as_bytes());
                event(&mut self.peer, handle, 3, &[u32::from(n == 0)]);
                handle
            })
            .collect();
        event(&mut self.peer, manager, 2, &[]);
        handles
    }

    /// Announces a window and returns its handle.
    pub fn open(&mut self, app_id: &str, states: &[u32]) -> u32 {
        let handle = SERVER + self.handles;
        self.handles += 1;
        self.open_at(handle, app_id, states);
        handle
    }

    /// Announces a window with a handle of this id, which may be one used before.
    pub fn open_at(&mut self, handle: u32, app_id: &str, states: &[u32]) {
        event(&mut self.peer, self.manager, 0, &[handle]);
        self.text(handle, 1, app_id.as_bytes());
        self.state(handle, states);
        self.done(handle);
    }

    pub fn text(&mut self, handle: u32, opcode: u16, text: &[u8]) {
        let mut bytes = text.to_vec();
        bytes.push(0);
        let mut words = Vec::new();
        string(&mut words, &bytes);
        event(&mut self.peer, handle, opcode, &words);
    }

    pub fn state(&mut self, handle: u32, states: &[u32]) {
        let mut words = vec![4 * states.len() as u32];
        words.extend(states);
        event(&mut self.peer, handle, 4, &words);
    }

    pub fn done(&mut self, handle: u32) {
        event(&mut self.peer, handle, 5, &[]);
    }

    pub fn pointer(&mut self, opcode: u16, words: &[u32]) {
        event(&mut self.peer, self.pointer, opcode, words);
    }

    pub fn frame(&mut self) {
        self.pointer(5, &[]);
    }

    /// Onto the middle of the task at `position`.
    pub fn over(&mut self, position: u32) {
        self.over_y(18 + 35 * position);
    }

    pub fn over_y(&mut self, y: u32) {
        let surface = self.surface;
        self.pointer(0, &[1, surface, 21 << 8, y << 8]);
        self.frame();
    }

    pub fn button(&mut self, button: u32, pressed: bool) {
        self.pointer(3, &[2, 0, button, u32::from(pressed)]);
        self.frame();
    }

    /// Clicks, and returns what was asked of windows.
    pub fn click(&mut self, position: u32, button: u32) -> Vec<(u32, u16)> {
        self.drain();
        self.over(position);
        self.button(button, true);
        self.button(button, false);
        self.asked()
    }

    /// Notches of the wheel, down if positive.
    pub fn wheel(&mut self, position: u32, notches: i32) -> Vec<(u32, u16)> {
        self.wheel_at(18 + 35 * position, notches)
    }

    /// Notches of the wheel at a height.
    pub fn wheel_at(&mut self, y: u32, notches: i32) -> Vec<(u32, u16)> {
        self.drain();
        self.over_y(y);
        self.pointer(9, &[0, (120 * notches) as u32]);
        self.pointer(4, &[0, 0, (15 * notches * 256) as u32]);
        self.frame();
        self.asked()
    }

    /// What was asked of windows and workspaces.
    pub fn asked(&mut self) -> Vec<(u32, u16)> {
        let workspaces = self.workspace_manager;
        self.drain()
            .iter()
            .filter(|r| r.0 >= SERVER || (workspaces != 0 && r.0 == workspaces))
            .map(|r| (r.0, r.1))
            .collect()
    }

    /// Still running, and ends cleanly.
    pub fn end(self) {
        self.finish();
    }

    /// The same, and what it printed.
    pub fn finish(self) -> String {
        self.bar.signal("TERM");
        let (status, output) = self.bar.exit();
        assert_eq!(status, Some(0), "{output}");
        assert!(!output.contains("panic"), "{output}");
        output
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
