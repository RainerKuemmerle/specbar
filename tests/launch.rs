//! A click on a launcher icon, with the compositor played by hand: the activation token, its
//! absence, and reaping.

mod common;

use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::{Bar, Fake};

const REGISTRY: u32 = 2;
const START: u32 = 3;
// Bound in the order of the announcements, after the first sync.
const COMPOSITOR: u32 = 4;
const LAYER_SHELL: u32 = 6;
const SEAT: u32 = 8;
const ACTIVATION: u32 = 9;

const BTN_LEFT: u32 = 0x110;

/// The next request: object, opcode and the arguments as words.
fn request(peer: &mut UnixStream) -> (u32, u16, Vec<u32>) {
    let mut header = [0; 8];
    peer.read_exact(&mut header).unwrap();
    let object = u32::from_ne_bytes(header[..4].try_into().unwrap());
    let second = u32::from_ne_bytes(header[4..].try_into().unwrap());
    let mut body = vec![0; (second >> 16) as usize - 8];
    peer.read_exact(&mut body).unwrap();
    let words = body
        .chunks(4)
        .map(|w| u32::from_ne_bytes(w.try_into().unwrap()))
        .collect();
    (object, second as u16, words)
}

fn until(peer: &mut UnixStream, object: u32, opcode: u16) -> Vec<u32> {
    loop {
        let (o, code, words) = request(peer);
        if (o, code) == (object, opcode) {
            return words;
        }
    }
}

struct Session {
    fake: Fake,
    bar: Bar,
    peer: UnixStream,
    surface: u32,
    /// What the started application writes.
    record: PathBuf,
}

/// A bar with one launcher entry, drawn and with a pointer, on a compositor with or without
/// `xdg_activation_v1`.
fn session(activation: bool) -> Session {
    let fake = Fake::new();
    let dir = fake.socket().parent().unwrap().to_owned();
    let record = dir.join("record");
    let stub = dir.join("stub");
    std::fs::write(
        &stub,
        "#!/bin/sh\nprintf '%s %s' \"${XDG_ACTIVATION_TOKEN-unset}\" \
         \"${DESKTOP_STARTUP_ID-unset}\" >\"$1.new\"\nmv \"$1.new\" \"$1\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    let entry = dir.join("app.desktop");
    let exec = format!("{} {}", stub.display(), record.display());
    std::fs::write(&entry, format!("[Desktop Entry]\nExec={exec}\n")).unwrap();
    let config = dir.join("config.toml");
    std::fs::write(
        &config,
        format!(
            "[panel]\nitems = [\"launcher\"]\n[launcher]\napps = [\"{}\"]\n",
            entry.display()
        ),
    )
    .unwrap();

    let listener = UnixListener::bind(fake.socket()).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_specbar"))
        .arg("-c")
        .arg(&config)
        .env_clear()
        .env("WAYLAND_DISPLAY", fake.socket())
        // Its own, which the application must not inherit.
        .env("XDG_ACTIVATION_TOKEN", "stale")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let bar = Bar(child);
    let (mut peer, _) = listener.accept().unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

    let mut globals = vec![
        ("wl_compositor", 6),
        ("wl_shm", 1),
        ("zwlr_layer_shell_v1", 4),
        ("wl_output", 4),
        ("wl_seat", 5),
    ];
    if activation {
        globals.push(("xdg_activation_v1", 1));
    }
    // wl_display.get_registry
    request(&mut peer);
    for (name, (interface, version)) in globals.iter().enumerate() {
        common::global(&mut peer, REGISTRY, name as u32 + 1, interface, *version);
    }
    common::event(&mut peer, START, 0, &[0]);

    let surface = until(&mut peer, COMPOSITOR, 0)[0];
    let layer = until(&mut peer, LAYER_SHELL, 0)[0];
    until(&mut peer, surface, 6);
    // zwlr_layer_surface_v1.configure
    common::event(&mut peer, layer, 0, &[1, 42, 800]);
    // drawn and committed
    until(&mut peer, surface, 6);
    // wl_seat.capabilities: a pointer
    common::event(&mut peer, SEAT, 0, &[1]);
    Session {
        fake,
        bar,
        peer,
        surface,
        record,
    }
}

impl Session {
    /// A left click on the first icon; returns the serial of the release.
    fn click(&mut self) -> u32 {
        let pointer = until(&mut self.peer, SEAT, 0)[0];
        // enter at (20, 18), in 24.8 fixed point
        let enter = [10, self.surface, 20 << 8, 18 << 8];
        common::event(&mut self.peer, pointer, 0, &enter);
        common::event(&mut self.peer, pointer, 3, &[11, 0, BTN_LEFT, 1]);
        common::event(&mut self.peer, pointer, 3, &[12, 0, BTN_LEFT, 0]);
        12
    }

    /// The request for a token; returns its object.
    fn token_request(&mut self, serial: u32) -> u32 {
        let token = until(&mut self.peer, ACTIVATION, 1)[0];
        // set_serial, set_surface, commit
        assert_eq!(until(&mut self.peer, token, 0), [serial, SEAT]);
        assert_eq!(until(&mut self.peer, token, 2), [self.surface]);
        until(&mut self.peer, token, 3);
        token
    }

    /// What the application recorded, once it has.
    fn recorded(&self) -> String {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(text) = std::fs::read_to_string(&self.record) {
                return text;
            }
            assert!(Instant::now() < deadline, "not started");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The application has been waited for, and the bar ends cleanly.
    fn finish(self) {
        let parent = self.bar.0.id().to_string();
        let children = || {
            std::fs::read_dir("/proc")
                .unwrap()
                .filter_map(|p| std::fs::read_to_string(p.ok()?.path().join("stat")).ok())
                .filter(|stat| {
                    let after = stat.rsplit(')').next().unwrap_or_default();
                    after.split_whitespace().nth(1) == Some(parent.as_str())
                })
                .count()
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while children() > 0 {
            assert!(Instant::now() < deadline, "a child was not reaped");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.bar.signal("TERM");
        assert_eq!(self.bar.exit(), (Some(0), String::new()));
        drop(self.fake);
    }
}

#[test]
fn without_activation_the_application_starts_at_once() {
    let mut session = session(false);
    session.click();
    assert_eq!(session.recorded(), "unset unset");
    session.finish();
}

#[test]
fn the_token_is_passed_to_the_application() {
    let mut session = session(true);
    let serial = session.click();
    let token = session.token_request(serial);
    assert!(!session.record.exists(), "started before its token");
    // xdg_activation_token_v1.done("tok"): the length with the NUL, then the padded text
    let text = u32::from_ne_bytes(*b"tok\0");
    common::event(&mut session.peer, token, 0, &[4, text]);
    assert_eq!(session.recorded(), "tok tok");
    // destroyed
    until(&mut session.peer, token, 4);
    session.finish();
}

#[test]
fn a_token_that_never_comes_does_not_hold_up_the_application() {
    let mut session = session(true);
    let serial = session.click();
    let token = session.token_request(serial);
    let asked = Instant::now();
    assert_eq!(session.recorded(), "unset unset");
    assert!(asked.elapsed() > Duration::from_millis(500), "did not wait");
    until(&mut session.peer, token, 4);
    session.finish();
}
