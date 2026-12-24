//! The IPC client on the loop, against a socket served by hand.

use std::future::poll_fn;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;
use std::time::{Duration, Instant};

use specbar::ipc::client::{Client, Step, Timing, Update, Wants};
use specbar::ipc::protocol::{
    self, EVENT_INPUT, EVENT_WINDOW, GET_INPUTS, GET_TREE, HEADER, RUN_COMMAND, SUBSCRIBE, frame,
};
use specbar::placement::Stamp;
use zruntime::{Runtime, Shared, SharedRuntime};

const OK: &[u8] = br#"{"success": true}"#;
const EMPTY: &[u8] = br#"{"nodes":[]}"#;

const TIMING: Timing = Timing {
    reply: Duration::from_millis(300),
    first: Duration::from_millis(20),
    longest: Duration::from_millis(80),
    settled: Duration::from_secs(60),
};

struct Server {
    dir: PathBuf,
    listener: UnixListener,
}

impl Server {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "specbar-ipc-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).unwrap();
        let listener = UnixListener::bind(dir.join("sock")).unwrap();
        listener.set_nonblocking(true).unwrap();
        Self { dir, listener }
    }

    fn path(&self) -> PathBuf {
        self.dir.join("sock")
    }

    fn accept(&self) -> Option<UnixStream> {
        let (peer, _) = self.listener.accept().ok()?;
        peer.set_nonblocking(false).unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        Some(peer)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn stamp(windows: u64) -> Stamp {
    Stamp {
        windows,
        workspaces: 1,
    }
}

/// Polls the client for `for_long`, and returns what mattered.
async fn run(
    runtime: &Runtime<Shared>,
    client: &mut Client,
    at: u64,
    for_long: Duration,
) -> Vec<Update> {
    let mut sleep = pin!(runtime.sleep(for_long));
    let mut updates = Vec::new();
    poll_fn(|cx| {
        while let Poll::Ready(update) = client.poll(cx, stamp(at)) {
            if update != Update::Nothing {
                updates.push(update);
            }
        }
        sleep.as_mut().poll(cx)
    })
    .await;
    updates
}

/// Lets the client write and read what is there.
async fn settle(runtime: &Runtime<Shared>, client: &mut Client, at: u64) -> Vec<Update> {
    run(runtime, client, at, Duration::from_millis(30)).await
}

/// The next request: its type and payload.
fn request(peer: &mut UnixStream) -> (u32, Vec<u8>) {
    let mut header = [0; HEADER];
    peer.read_exact(&mut header).unwrap();
    assert_eq!(&header[..9], b"labwc-ipc");
    let length = u32::from_ne_bytes(header[9..13].try_into().unwrap());
    let mut payload = vec![0; length as usize];
    peer.read_exact(&mut payload).unwrap();
    (
        u32::from_ne_bytes(header[13..].try_into().unwrap()),
        payload,
    )
}

/// Whether the client has sent nothing more.
fn quiet(peer: &mut UnixStream) -> bool {
    peer.set_nonblocking(true).unwrap();
    let got = peer.read(&mut [0; 1]);
    peer.set_nonblocking(false).unwrap();
    got.is_err()
}

fn send(peer: &mut UnixStream, kind: u32, payload: &[u8]) {
    peer.write_all(&frame(kind, payload)).unwrap();
}

fn tree_of(update: &Update) -> Stamp {
    match update {
        Update::Tree(_, stamp) => *stamp,
        other => panic!("not a tree: {other:?}"),
    }
}

/// A test on the loop.
fn on_loop<F: AsyncFnOnce(Runtime<Shared>)>(test: F) {
    zruntime::block_on(async { test(SharedRuntime::current().unwrap()).await });
}

/// Polls the client until it has something to tell, however long that takes.
async fn next(runtime: &Runtime<Shared>, client: &mut Client, at: u64) -> Update {
    loop {
        if let Some(update) = settle(runtime, client, at).await.into_iter().next() {
            return update;
        }
    }
}

/// A connected client that has had its first tree.
async fn up(runtime: &Runtime<Shared>, server: &Server) -> (Client, UnixStream) {
    up_with(runtime, server, TIMING).await
}

async fn up_with(
    runtime: &Runtime<Shared>,
    server: &Server,
    timing: Timing,
) -> (Client, UnixStream) {
    let mut client = Client::new(runtime, Some(server.path()), timing);
    let mut peer = server.accept().unwrap();
    assert!(client.starting() && !client.up());
    settle(runtime, &mut client, 1).await;
    assert_eq!(request(&mut peer), (SUBSCRIBE, br#"["window"]"#.to_vec()));
    assert_eq!(request(&mut peer), (GET_TREE, vec![]));
    send(&mut peer, SUBSCRIBE, OK);
    send(&mut peer, GET_TREE, EMPTY);
    let updates = settle(runtime, &mut client, 2).await;
    assert_eq!(tree_of(&updates[0]), stamp(1));
    assert!(client.up() && !client.starting());
    (client, peer)
}

#[test]
fn without_an_address_nothing_is_tried() {
    on_loop(async |runtime| {
        let mut client = Client::new(&runtime, None, TIMING);
        client.want_tree();
        assert!(!client.enabled() && !client.starting() && !client.up());
        assert_eq!(settle(&runtime, &mut client, 1).await, []);
    });
}

#[test]
fn events_are_coalesced_to_one_request_in_flight() {
    on_loop(async |runtime| {
        let server = Server::new();
        let (mut client, mut peer) = up(&runtime, &server).await;
        for change in ["new", "close", "something-newer"] {
            let event = format!(r#"{{"change":"{change}"}}"#);
            send(&mut peer, EVENT_WINDOW, event.as_bytes());
        }
        settle(&runtime, &mut client, 3).await;
        assert_eq!(request(&mut peer).0, GET_TREE);
        assert!(quiet(&mut peer));
        // events while it is in flight, and messages of kinds not known
        send(&mut peer, EVENT_WINDOW, b"not even JSON");
        send(&mut peer, EVENT_WINDOW, b"{}");
        send(&mut peer, 0x8000_0000, b"{}");
        send(&mut peer, 77, b"");
        client.want_tree();
        assert_eq!(settle(&runtime, &mut client, 4).await, []);
        assert!(quiet(&mut peer));
        // its reply is for the windows of then, and one more request follows
        send(&mut peer, GET_TREE, EMPTY);
        let updates = settle(&runtime, &mut client, 5).await;
        assert_eq!(tree_of(&updates[0]), stamp(3));
        assert_eq!(request(&mut peer).0, GET_TREE);
        send(&mut peer, GET_TREE, EMPTY);
        let updates = settle(&runtime, &mut client, 6).await;
        assert_eq!(tree_of(&updates[0]), stamp(5));
        // a reply that was not asked for
        send(&mut peer, GET_TREE, b"rubbish");
        assert_eq!(settle(&runtime, &mut client, 7).await, []);
        assert!(client.up());
        // no timer is left: nothing happens long after the reply time
        assert_eq!(run(&runtime, &mut client, 8, TIMING.reply * 2).await, []);
        assert!(client.up() && quiet(&mut peer));
    });
}

/// The client gives the peer up after `bytes`, and comes back.
fn fails_on(bytes: &[u8], close: bool) {
    on_loop(async |runtime| {
        let server = Server::new();
        let (mut client, mut peer) = up(&runtime, &server).await;
        client.want_tree();
        settle(&runtime, &mut client, 1).await;
        request(&mut peer);
        peer.write_all(bytes).unwrap();
        if close {
            drop(peer);
        }
        // the reply time passes for what stays silent
        let updates = run(&runtime, &mut client, 1, TIMING.reply * 2).await;
        assert!(updates.contains(&Update::Lost), "{updates:?}");
        assert!(!client.up() && !client.starting());
        assert!(server.accept().is_some(), "no reconnect");
    });
}

#[test]
fn a_wrong_magic_ends_the_connection() {
    fails_on(b"i3-ipc\x02\0\0\0\x04\0\0\0{}", false);
}

#[test]
fn an_oversized_message_ends_the_connection() {
    let mut header = frame(GET_TREE, b"");
    header[9..13].copy_from_slice(&(protocol::MAX_PAYLOAD as u32 + 1).to_ne_bytes());
    fails_on(&header, false);
}

#[test]
fn a_malformed_tree_ends_the_connection() {
    fails_on(&frame(GET_TREE, br#"{"nodes": 1}"#), false);
    fails_on(&frame(GET_TREE, b"{\"nodes\":["), false);
}

#[test]
fn a_truncated_message_ends_with_the_reply_time() {
    fails_on(&frame(GET_TREE, EMPTY)[..HEADER + 3], false);
}

#[test]
fn a_disconnect_within_a_message_ends_the_connection() {
    fails_on(&frame(GET_TREE, EMPTY)[..5], true);
    fails_on(b"", true);
}

#[test]
fn a_reply_that_never_comes_ends_the_connection() {
    fails_on(b"", false);
}

#[test]
fn a_flood_of_events_is_no_reply() {
    on_loop(async |runtime| {
        let server = Server::new();
        let (mut client, mut peer) = up(&runtime, &server).await;
        client.want_tree();
        settle(&runtime, &mut client, 1).await;
        let started = Instant::now();
        let mut lost = false;
        while !lost && started.elapsed() < TIMING.reply * 4 {
            // the client may have hung up already
            let _ = peer.write_all(&frame(EVENT_WINDOW, b"{}"));
            let updates = run(&runtime, &mut client, 1, Duration::from_millis(5)).await;
            lost = updates.contains(&Update::Lost);
        }
        assert!(lost);
    });
}

#[test]
fn a_refused_subscription_ends_the_connection() {
    on_loop(async |runtime| {
        let server = Server::new();
        let mut client = Client::new(&runtime, Some(server.path()), TIMING);
        let mut peer = server.accept().unwrap();
        send(&mut peer, SUBSCRIBE, br#"{"success": false}"#);
        assert_eq!(settle(&runtime, &mut client, 1).await, [Update::Lost]);
        assert!(!client.starting());
    });
}

#[test]
fn a_large_tree_is_read_in_pieces() {
    on_loop(async |runtime| {
        let server = Server::new();
        // This is about size, not time: megabytes may take longer than the other tests' short
        // wait for a reply on a busy machine.
        let timing = Timing {
            reply: Timing::default().reply,
            ..TIMING
        };
        let (mut client, mut peer) = up_with(&runtime, &server, timing).await;
        client.want_tree();
        settle(&runtime, &mut client, 1).await;
        request(&mut peer);
        let mut tree = br#"{"nodes":[],"padding":""#.to_vec();
        tree.resize(protocol::MAX_PAYLOAD - 2, b'x');
        tree.extend(b"\"}");
        let writing = std::thread::spawn(move || {
            send(&mut peer, GET_TREE, &tree);
            peer
        });
        // A client that gives up says `Lost`, which ends this too.
        tree_of(&next(&runtime, &mut client, 1).await);
        drop(writing.join().unwrap());
    });
}

#[test]
fn a_missing_socket_is_retried_with_a_growing_delay_until_it_is_there() {
    on_loop(async |runtime| {
        let server = Server::new();
        let path = server.dir.join("later");
        let started = Instant::now();
        let mut client = Client::new(&runtime, Some(path.clone()), TIMING);
        assert!(client.enabled() && !client.starting() && !client.up());
        run(&runtime, &mut client, 1, Duration::from_millis(300)).await;
        let listener = UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        run(&runtime, &mut client, 1, TIMING.longest * 2).await;
        let (mut peer, _) = listener.accept().expect("no reconnect");
        assert_eq!(request(&mut peer).0, SUBSCRIBE);
        assert!(started.elapsed() < Duration::from_secs(3));
    });
}

#[test]
fn a_peer_that_keeps_dropping_is_tried_less_and_less() {
    on_loop(async |runtime| {
        let server = Server::new();
        let mut client = Client::new(&runtime, Some(server.path()), TIMING);
        let mut connections = 0;
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(500) {
            connections += std::iter::from_fn(|| server.accept()).count();
            run(&runtime, &mut client, 1, Duration::from_millis(5)).await;
        }
        // 20, 40, then every 80 ms
        assert!((4..=10).contains(&connections), "{connections}");
    });
}

const REFUSED: &[u8] = br#"{"success": false}"#;
const DONE: &[u8] = br#"[ { "success": true } ]"#;
const UNKNOWN: &[u8] = br#"[ { "success": false, "error": "Unknown command" } ]"#;
const PROBE: &[u8] = b"input type:keyboard xkb_switch_layout 999";
const NEXT: &[u8] = b"input type:keyboard xkb_switch_layout next";
const PREVIOUS: &[u8] = b"input type:keyboard xkb_switch_layout prev";

fn keyboard(active: usize) -> String {
    format!(
        r#"{{"type":"keyboard","xkb_layout_names":["German","French"],"xkb_active_layout_index":{active}}}"#
    )
}

fn event(active: usize) -> Vec<u8> {
    format!(r#"{{"change":"xkb_layout","input":{}}}"#, keyboard(active)).into_bytes()
}

fn wanting(runtime: &Runtime<Shared>, server: &Server, windows: bool) -> (Client, UnixStream) {
    let wants = Wants {
        windows,
        layouts: true,
    };
    let client = Client::wanting(runtime, Some(server.path()), TIMING, "", wants);
    (client, server.accept().unwrap())
}

fn active(client: &Client) -> Option<usize> {
    client.layouts().map(|l| l.active)
}

/// A client for the layouts alone that knows them.
async fn knowing(runtime: &Runtime<Shared>, server: &Server) -> (Client, UnixStream) {
    let (mut client, mut peer) = wanting(runtime, server, false);
    settle(runtime, &mut client, 1).await;
    assert_eq!(request(&mut peer), (SUBSCRIBE, br#"["input"]"#.to_vec()));
    send(&mut peer, SUBSCRIBE, OK);
    settle(runtime, &mut client, 1).await;
    assert_eq!(request(&mut peer), (RUN_COMMAND, PROBE.to_vec()));
    send(&mut peer, RUN_COMMAND, DONE);
    settle(runtime, &mut client, 0).await;
    assert_eq!(request(&mut peer), (GET_INPUTS, vec![]));
    send(
        &mut peer,
        GET_INPUTS,
        format!("[{}]", keyboard(0)).as_bytes(),
    );
    let updates = settle(runtime, &mut client, 1).await;
    assert_eq!(updates, [Update::Layouts]);
    assert_eq!(active(&client), Some(0));
    assert!(!client.starting() && !client.windows() && quiet(&mut peer));
    (client, peer)
}

#[test]
fn the_layouts_follow_the_events_and_no_tree_is_read() {
    on_loop(async |runtime| {
        let server = Server::new();
        let (mut client, mut peer) = knowing(&runtime, &server).await;
        client.want_tree();
        send(&mut peer, EVENT_INPUT, &event(1));
        assert_eq!(settle(&runtime, &mut client, 1).await, [Update::Layouts]);
        assert_eq!(active(&client), Some(1));
        // the same again, nonsense, and other changes
        send(&mut peer, EVENT_INPUT, &event(1));
        send(&mut peer, EVENT_INPUT, b"nonsense");
        send(
            &mut peer,
            EVENT_INPUT,
            br#"{"change":"removed","input":{}}"#,
        );
        assert_eq!(settle(&runtime, &mut client, 1).await, []);
        assert_eq!(active(&client), Some(1));
        // and no timer is left to end the connection
        assert_eq!(run(&runtime, &mut client, 1, TIMING.reply * 2).await, []);
        assert!(quiet(&mut peer));
    });
}

#[test]
fn one_command_is_in_flight_and_one_step_waits() {
    on_loop(async |runtime| {
        let server = Server::new();
        let (mut client, mut peer) = knowing(&runtime, &server).await;
        client.switch(Step::Next);
        settle(&runtime, &mut client, 1).await;
        assert_eq!(request(&mut peer), (RUN_COMMAND, NEXT.to_vec()));
        for _ in 0..100 {
            client.switch(Step::Next);
            client.switch(Step::Previous);
        }
        settle(&runtime, &mut client, 1).await;
        assert!(quiet(&mut peer));
        send(&mut peer, RUN_COMMAND, DONE);
        settle(&runtime, &mut client, 1).await;
        assert_eq!(request(&mut peer), (RUN_COMMAND, PREVIOUS.to_vec()));
        send(&mut peer, RUN_COMMAND, DONE);
        settle(&runtime, &mut client, 1).await;
        assert!(quiet(&mut peer));
    });
}

#[test]
fn an_unanswered_command_ends_the_connection() {
    on_loop(async |runtime| {
        let server = Server::new();
        let (mut client, _peer) = knowing(&runtime, &server).await;
        client.switch(Step::Next);
        assert_eq!(next(&runtime, &mut client, 1).await, Update::Lost);
        assert_eq!(client.layouts(), None);
        // and a step of then is not asked of the next connection
        client.switch(Step::Next);
        loop {
            settle(&runtime, &mut client, 1).await;
            if let Some(mut peer) = server.accept() {
                settle(&runtime, &mut client, 1).await;
                assert_eq!(request(&mut peer).0, SUBSCRIBE);
                assert!(quiet(&mut peer));
                break;
            }
        }
    });
}

#[test]
fn a_compositor_without_input_events_still_says_where_windows_are() {
    on_loop(async |runtime| {
        let server = Server::new();
        let (mut client, mut peer) = wanting(&runtime, &server, true);
        settle(&runtime, &mut client, 1).await;
        assert_eq!(request(&mut peer), (SUBSCRIBE, br#"["window"]"#.to_vec()));
        assert_eq!(request(&mut peer), (SUBSCRIBE, br#"["input"]"#.to_vec()));
        assert_eq!(request(&mut peer), (GET_TREE, vec![]));
        send(&mut peer, SUBSCRIBE, OK);
        send(&mut peer, SUBSCRIBE, REFUSED);
        send(&mut peer, GET_TREE, EMPTY);
        let updates = settle(&runtime, &mut client, 2).await;
        assert_eq!(tree_of(&updates[0]), stamp(1));
        assert!(client.up() && !client.starting());
        client.switch(Step::Next);
        send(&mut peer, EVENT_INPUT, &event(1));
        send(&mut peer, EVENT_WINDOW, b"{}");
        settle(&runtime, &mut client, 3).await;
        assert_eq!(request(&mut peer), (GET_TREE, vec![]));
        assert!(quiet(&mut peer));
        assert_eq!(client.layouts(), None);
    });
}

#[test]
fn a_malformed_reply_about_the_keyboard_ends_the_connection() {
    for reply in [&b"{}"[..], b"[[[[", b""] {
        on_loop(async |runtime| {
            let server = Server::new();
            let (mut client, mut peer) = wanting(&runtime, &server, false);
            settle(&runtime, &mut client, 1).await;
            send(&mut peer, SUBSCRIBE, OK);
            settle(&runtime, &mut client, 1).await;
            send(&mut peer, RUN_COMMAND, DONE);
            settle(&runtime, &mut client, 1).await;
            send(&mut peer, GET_INPUTS, reply);
            assert_eq!(next(&runtime, &mut client, 1).await, Update::Lost);
        });
    }
}

/// An earlier IPC of the fork takes the subscription and tells the layouts, but has no events: a
/// name read once would go stale, so it is not asked for.
#[test]
fn a_compositor_that_cannot_switch_is_not_asked_for_layouts() {
    on_loop(async |runtime| {
        let server = Server::new();
        let (mut client, mut peer) = wanting(&runtime, &server, false);
        settle(&runtime, &mut client, 1).await;
        assert_eq!(request(&mut peer), (SUBSCRIBE, br#"["input"]"#.to_vec()));
        send(&mut peer, SUBSCRIBE, OK);
        settle(&runtime, &mut client, 1).await;
        assert_eq!(request(&mut peer), (RUN_COMMAND, PROBE.to_vec()));
        send(&mut peer, RUN_COMMAND, UNKNOWN);
        settle(&runtime, &mut client, 1).await;
        assert!(!client.starting());
        client.switch(Step::Next);
        // nothing more is asked, and no reply is awaited
        assert_eq!(run(&runtime, &mut client, 1, TIMING.reply * 2).await, []);
        assert!(quiet(&mut peer));
        assert_eq!(client.layouts(), None);
    });
}
