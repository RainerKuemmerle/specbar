//! The bar is started again after a crash and only then. The compositor is played by hand, and a
//! crash by SIGKILL, which leaves no core dump.

mod common;

use std::io::Read;
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::Command;
use std::time::{Duration, Instant};

use common::{Bar, Fake};

fn listen(fake: &Fake) -> UnixListener {
    let listener = UnixListener::bind(fake.socket()).unwrap();
    listener.set_nonblocking(true).unwrap();
    listener
}

/// The next bar to connect, which has sent its first request.
fn accept(listener: &UnixListener) -> UnixStream {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok((mut peer, _)) = listener.accept() {
            peer.set_nonblocking(false).unwrap();
            peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            peer.read_exact(&mut [0; 12]).unwrap();
            return peer;
        }
        assert!(Instant::now() < deadline, "did not connect");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn kill(signal: &str, pid: u32) {
    let status = Command::new("kill")
        .args(["-s", signal, &pid.to_string()])
        .status()
        .unwrap();
    assert!(status.success());
}

/// Whether the process is there and not only waiting to be collected.
fn alive(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        stat.rsplit(')')
            .next()
            .is_some_and(|s| !s.trim_start().starts_with('Z'))
    })
}

fn gone(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while alive(pid) {
        assert!(Instant::now() < deadline, "{pid} is still there");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn started() -> (Fake, UnixListener, Bar, UnixStream) {
    let fake = Fake::new();
    let listener = listen(&fake);
    let bar = fake.specbar(&[]);
    let peer = accept(&listener);
    (fake, listener, bar, peer)
}

#[test]
fn a_crashed_bar_comes_back_and_one_that_keeps_crashing_is_left() {
    let (_fake, listener, bar, mut peer) = started();
    let mut last = 0;
    for _ in 0..3 {
        let pid = bar.pid();
        assert_ne!(pid, last);
        last = pid;
        kill("KILL", pid);
        peer = accept(&listener);
    }
    kill("KILL", bar.pid());
    let (status, output) = bar.exit();
    assert_eq!(status, Some(128 + 9), "{output}");
    assert_eq!(output.matches("starting it again").count(), 3, "{output}");
    assert!(output.contains("giving up"), "{output}");
    assert!(listener.accept().is_err());
    drop(peer);
}

#[test]
fn a_lost_compositor_ends_it_for_good() {
    let (_fake, listener, bar, peer) = started();
    drop(peer);
    let (status, output) = bar.exit();
    assert_eq!(status, Some(1), "{output}");
    assert!(output.contains("lost the Wayland connection"), "{output}");
    assert!(!output.contains("again"), "{output}");
    assert!(listener.accept().is_err());
}

#[test]
fn a_signal_to_either_ends_both_cleanly() {
    for signal in ["TERM", "INT"] {
        for of_the_bar in [false, true] {
            let (_fake, _listener, bar, _peer) = started();
            let pid = bar.pid();
            kill(signal, if of_the_bar { pid } else { bar.0.id() });
            assert_eq!(bar.exit(), (Some(0), String::new()), "{signal}");
            gone(pid);
        }
    }
}

#[test]
fn a_signal_between_a_crash_and_the_restart_ends_it() {
    let (_fake, listener, bar, _peer) = started();
    kill("KILL", bar.pid());
    // Within the pause before the restart.
    std::thread::sleep(Duration::from_millis(200));
    bar.signal("TERM");
    let (status, output) = bar.exit();
    assert_eq!(status, Some(0), "{output}");
    assert!(listener.accept().is_err());
}

#[test]
fn the_bar_does_not_outlive_a_killed_supervisor() {
    let (_fake, listener, mut bar, _peer) = started();
    let pid = bar.pid();
    bar.0.kill().unwrap();
    gone(pid);
    assert!(listener.accept().is_err());
}
