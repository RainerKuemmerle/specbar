//! The outcomes of specs/001-project-skeleton/contracts/cli.md.

mod common;

use std::os::unix::net::UnixListener;

use common::Fake;

fn assert_fails(outcome: (Option<i32>, String), prefix: &str) {
    let (status, output) = outcome;
    assert_eq!(status, Some(1), "{output}");
    assert_eq!(output.lines().count(), 1, "{output}");
    assert!(output.starts_with(prefix), "{output}");
}

const CANNOT: &str = "specbar: cannot connect to the Wayland compositor: ";
const LOST: &str = "specbar: lost the Wayland connection: ";

#[test]
fn sigterm_and_sigint_exit_cleanly() {
    for signal in ["TERM", "INT"] {
        let fake = Fake::new();
        let (bar, _peer) = fake.connected();
        bar.signal(signal);
        assert_eq!(bar.exit(), (Some(0), String::new()), "SIG{signal}");
    }
}

#[test]
fn an_argument_is_rejected() {
    let (status, output) = Fake::new().specbar(&["--colour"]).exit();
    assert_eq!(status, Some(2));
    assert_eq!(output, "specbar: unexpected argument: --colour\n");
}

#[test]
fn a_missing_socket_is_reported() {
    assert_fails(Fake::new().specbar(&[]).exit(), CANNOT);
}

#[test]
fn a_refusing_socket_is_reported() {
    let fake = Fake::new();
    // Dropping the listener leaves a socket file that nobody listens on.
    drop(UnixListener::bind(fake.socket()).unwrap());
    assert_fails(fake.specbar(&[]).exit(), CANNOT);
}

#[test]
fn a_closed_connection_is_reported() {
    let fake = Fake::new();
    let (bar, peer) = fake.connected();
    drop(peer);
    assert_fails(bar.exit(), LOST);
}

#[test]
fn a_protocol_error_is_reported_with_its_message() {
    let fake = Fake::new();
    let (bar, mut peer) = fake.connected();
    common::protocol_error(&mut peer, "the test says no");
    let (status, output) = bar.exit();
    assert!(output.contains("the test says no"), "{output}");
    assert_fails((status, output), LOST);
}

#[test]
fn garbage_from_the_compositor_is_reported() {
    let fake = Fake::new();
    let (bar, mut peer) = fake.connected();
    std::io::Write::write_all(&mut peer, &[0xff; 64]).unwrap();
    assert_fails(bar.exit(), LOST);
}
