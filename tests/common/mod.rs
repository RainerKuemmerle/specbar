//! A compositor that only owns a socket, so that the binary can be tested without one.
#![allow(dead_code)] // each test file uses its own part

pub mod ipc;
pub mod session;

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// A temporary directory holding the socket, removed on drop.
pub struct Fake {
    dir: PathBuf,
    /// More of the bar's environment.
    env: Vec<(String, String)>,
    /// Of `zwlr_layer_shell_v1`, in a session.
    pub layer_version: u32,
}

impl Fake {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "specbar-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).unwrap();
        Self {
            dir,
            env: Vec::new(),
            layer_version: 4,
        }
    }

    pub fn socket(&self) -> PathBuf {
        self.dir.join("wayland-test")
    }

    /// A path next to the socket.
    pub fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    pub fn set_env(&mut self, name: &str, value: &str) {
        self.env.push((name.to_owned(), value.to_owned()));
    }

    /// Starts the binary with an environment that names only this socket.
    pub fn specbar(&self, args: &[&str]) -> Bar {
        self.specbar_env(args, &[])
    }

    fn specbar_env(&self, args: &[&str], env: &[(&str, &Path)]) -> Bar {
        let child = Command::new(env!("CARGO_BIN_EXE_specbar"))
            .args(args)
            .env_clear()
            .env("WAYLAND_DISPLAY", self.socket())
            // Not the language of whoever runs the tests.
            .env("LANG", "C.UTF-8")
            // Never the system's own bus, which has the machine's battery.
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}", self.file("no-system-bus").display()),
            )
            // Nor the desktop's sound server.
            .env(
                "PULSE_SERVER",
                format!("unix:{}", self.file("no-sound-server").display()),
            )
            .env("PIPEWIRE_REMOTE", self.file("no-pipewire"))
            // Never the machine's backlight.
            .env("SPECBAR_BACKLIGHT_DIR", self.file("no-backlight"))
            .env("PULSE_COOKIE", self.file("no-cookie"))
            .envs(self.env.iter().map(|(name, value)| (name, value)))
            .envs(env.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Bar(child)
    }

    /// Starts the binary and waits until it has sent its first request.
    pub fn connected(&self) -> (Bar, UnixStream) {
        self.connected_with(&[])
    }

    pub fn connected_with(&self, args: &[&str]) -> (Bar, UnixStream) {
        self.connected_env(args, &[])
    }

    pub fn connected_env(&self, args: &[&str], env: &[(&str, &Path)]) -> (Bar, UnixStream) {
        let listener = UnixListener::bind(self.socket()).unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut bar = self.specbar_env(args, env);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut peer = loop {
            match listener.accept() {
                Ok((peer, _)) => break peer,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(bar.0.try_wait().unwrap().is_none(), "exited early");
                    assert!(Instant::now() < deadline, "did not connect");
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("accept: {e}"),
            }
        };
        peer.set_nonblocking(false).unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        // wl_display.get_registry is 12 bytes.
        peer.read_exact(&mut [0; 12]).unwrap();
        (bar, peer)
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The running binary, killed on drop if a test fails.
pub struct Bar(pub Child);

impl Bar {
    /// The process that is the bar: the one child of the supervisor, which is what was started.
    pub fn pid(&self) -> u32 {
        let id = self.0.id();
        let path = format!("/proc/{id}/task/{id}/children");
        let children = std::fs::read_to_string(path).unwrap();
        let child = children.split_whitespace().next();
        child.expect("no bar process").parse().unwrap()
    }

    pub fn signal(&self, name: &str) {
        let status = Command::new("kill")
            .args(["-s", name, &self.0.id().to_string()])
            .status()
            .unwrap();
        assert!(status.success());
    }

    /// Waits at most one second for the exit; returns the status code and both outputs.
    pub fn exit(mut self) -> (Option<i32>, String) {
        let deadline = Instant::now() + Duration::from_secs(1);
        let status = loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "still running after 1 s");
            std::thread::sleep(Duration::from_millis(5));
        };
        let mut output = String::new();
        self.0
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut output)
            .unwrap();
        self.0
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut output)
            .unwrap();
        (status.code(), output)
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Threads of the process and how often they have gone to sleep, which is once per wakeup.
pub fn threads_and_sleeps(pid: u32) -> (usize, u64) {
    let mut threads = 0;
    let mut sleeps = 0;
    for task in std::fs::read_dir(format!("/proc/{pid}/task")).unwrap() {
        let status = std::fs::read_to_string(task.unwrap().path().join("status")).unwrap();
        let count = status
            .lines()
            .find_map(|line| line.strip_prefix("voluntary_ctxt_switches:"))
            .unwrap();
        threads += 1;
        sleeps += count.trim().parse::<u64>().unwrap();
    }
    (threads, sleeps)
}

/// The bytes of a `wl_display.error` event.
pub fn protocol_error(peer: &mut UnixStream, message: &str) {
    let mut text = message.as_bytes().to_vec();
    text.push(0);
    let length = text.len() as u32;
    text.resize(text.len().next_multiple_of(4), 0);
    let size = 8 + 12 + text.len() as u32;

    let mut event = Vec::new();
    // sender, size and opcode, object, code, string length
    for word in [1, size << 16, 1, 0, length] {
        event.extend_from_slice(&word.to_ne_bytes());
    }
    event.extend_from_slice(&text);
    peer.write_all(&event).unwrap();
}

/// Sends an event whose arguments are words.
pub fn event(peer: &mut UnixStream, object: u32, opcode: u16, words: &[u32]) {
    let size = 8 + 4 * words.len() as u32;
    let mut event = Vec::new();
    for word in [object, size << 16 | u32::from(opcode)].iter().chain(words) {
        event.extend_from_slice(&word.to_ne_bytes());
    }
    peer.write_all(&event).unwrap();
}

/// The next request: object, opcode and the arguments as words.
pub fn request(peer: &mut UnixStream) -> (u32, u16, Vec<u32>) {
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

/// Requests up to and including the first of this object and opcode.
pub fn until(peer: &mut UnixStream, object: u32, opcode: u16) -> Vec<u32> {
    loop {
        let (o, code, words) = request(peer);
        if (o, code) == (object, opcode) {
            return words;
        }
    }
}

/// `wl_registry.global`
pub fn global(peer: &mut UnixStream, registry: u32, name: u32, interface: &str, version: u32) {
    let mut text = interface.as_bytes().to_vec();
    text.push(0);
    let length = text.len() as u32;
    text.resize(text.len().next_multiple_of(4), 0);
    let mut words = vec![name, length];
    words.extend(
        text.as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_ne_bytes(*w)),
    );
    words.push(version);
    event(peer, registry, 0, &words);
}
