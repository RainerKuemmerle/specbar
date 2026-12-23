//! What the bar asks of a compositor, played by hand: missing globals and closed surfaces.

mod common;

use std::io::Read;
use std::os::unix::net::UnixStream;

use common::Fake;

// Object ids as the client hands them out: it never reuses one that was not deleted.
const DISPLAY: u32 = 1;
const REGISTRY: u32 = 2;
const START: u32 = 3;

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

/// Requests up to and including the first of this object and opcode.
fn until(peer: &mut UnixStream, object: u32, opcode: u16) -> Vec<u32> {
    loop {
        let (o, code, words) = request(peer);
        if (o, code) == (object, opcode) {
            return words;
        }
    }
}

/// Announces globals, then answers the first `sync`.
fn start(peer: &mut UnixStream, globals: &[(&str, u32)]) {
    for (name, (interface, version)) in globals.iter().enumerate() {
        common::global(peer, REGISTRY, name as u32 + 1, interface, *version);
    }
    common::event(peer, START, 0, &[0]);
}

#[test]
fn a_compositor_without_layer_shell_is_reported() {
    let fake = Fake::new();
    let (bar, mut peer) = fake.connected();
    start(&mut peer, &[("wl_compositor", 6), ("wl_shm", 1)]);
    assert_eq!(
        bar.exit(),
        (
            Some(1),
            "specbar: the compositor does not offer zwlr_layer_shell_v1\n".to_owned()
        )
    );
}

#[test]
fn a_closed_surface_is_recreated_a_few_times() {
    let fake = Fake::new();
    let (bar, mut peer) = fake.connected();
    start(
        &mut peer,
        &[
            ("wl_compositor", 6),
            ("wl_shm", 1),
            ("zwlr_layer_shell_v1", 4),
            ("wl_output", 4),
        ],
    );
    // Bound in the order of the announcements, after the first sync.
    let (compositor, layer_shell) = (4, 6);
    for round in 0..4 {
        let surface = until(&mut peer, compositor, 0)[0];
        let layer = until(&mut peer, layer_shell, 0)[0];
        // the initial commit
        until(&mut peer, surface, 6);
        // zwlr_layer_surface_v1.closed
        common::event(&mut peer, layer, 1, &[]);
        // destroys the layer surface and the surface
        until(&mut peer, layer, 7);
        until(&mut peer, surface, 0);
        if round < 3 {
            let callback = until(&mut peer, DISPLAY, 0)[0];
            common::event(&mut peer, callback, 0, &[0]);
        }
    }
    // Given up: nothing more is asked for, and the bar keeps running.
    peer.set_read_timeout(Some(std::time::Duration::from_millis(300)))
        .unwrap();
    let mut rest = [0; 64];
    assert!(peer.read(&mut rest).is_err(), "another request");
    bar.signal("TERM");
    assert_eq!(bar.exit(), (Some(0), String::new()));
}
