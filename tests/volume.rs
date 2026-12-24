//! The volume against a made-up sound server, and a running bar.

mod common;
#[path = "common/pulse.rs"]
mod pulse;

use std::cell::RefCell;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::time::{Duration, Instant};

use common::session::{LEFT, MIDDLE, Popups, Session};
use common::{Fake, event};
use pulse::Server;
use specbar::volume::Sink;
use specbar::volume::client::{Client, Timing};
use zruntime::SharedRuntime;

fn timing() -> Timing {
    Timing {
        reply: Duration::from_millis(500),
        first: Duration::from_millis(20),
        longest: Duration::from_millis(100),
        settled: Duration::from_secs(10),
    }
}

/// Polls the client while `test` runs.
async fn drive<T>(client: &RefCell<Client>, test: impl Future<Output = T>) -> T {
    let mut test = pin!(test);
    poll_fn(|cx| {
        while client.borrow_mut().poll(cx).is_ready() {}
        let result = test.as_mut().poll(cx);
        // What the test asked for is sent at once.
        while client.borrow_mut().poll(cx).is_ready() {}
        result
    })
    .await
}

/// Waits until the sink is as `done` wants it.
async fn wait(what: &str, client: &RefCell<Client>, done: impl Fn(Option<&Sink>) -> bool) {
    let runtime = SharedRuntime::current().unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let sink = client.borrow().sink();
        if done(sink.as_ref()) {
            return;
        }
        assert!(Instant::now() < deadline, "no {what}: {sink:?}");
        runtime.sleep(Duration::from_millis(5)).await;
    }
}

fn at(percent: u32) -> impl Fn(Option<&Sink>) -> bool {
    move |sink| sink.is_some_and(|s| s.percent() == percent)
}

fn none(sink: Option<&Sink>) -> bool {
    sink.is_none()
}

#[test]
fn follows_the_server_through_changes_nonsense_and_absence() {
    let fake = Fake::new();
    let socket = fake.file("pulse");
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        // Not there yet when the bar starts.
        let client = RefCell::new(Client::new(&runtime, Some(socket.clone()), timing()));
        drive(&client, async {
            runtime.sleep(Duration::from_millis(100)).await;
            assert_eq!(client.borrow().sink(), None);
            let server = Server::start(&socket);
            server.command("sink one vol=40,20 desc=First output");
            server.command("sink two vol=70 bt=1");
            server.command("default one");
            wait("first", &client, at(40)).await;
            let sink = client.borrow().sink().unwrap();
            assert_eq!(sink.description, "First output");
            assert!(!sink.muted && !sink.bluetooth);

            server.command("sink one mute=1");
            wait("muted", &client, |s| s.is_some_and(|s| s.muted)).await;
            server.command("default two");
            wait("other default", &client, at(70)).await;
            assert!(client.borrow().sink().unwrap().bluetooth);
            server.command("remove two");
            wait("device gone", &client, none).await;
            server.command("sink two vol=65");
            wait("device back", &client, at(65)).await;
            server.command("default none");
            wait("no default", &client, none).await;
            server.command("default one");
            wait("default again", &client, at(40)).await;

            server.command("unknown");
            server.command("sink one vol=41");
            wait("after the unknown", &client, at(41)).await;
            assert_eq!(server.accepted(), 1, "the unknown is ignored");

            // Each of these ends the connection; another is made.
            for (n, nonsense) in ["garbage", "huge", "cut", "drop"].into_iter().enumerate() {
                server.command(nonsense);
                wait(nonsense, &client, none).await;
                wait("reconnection", &client, at(41)).await;
                assert_eq!(server.accepted(), n as u64 + 2, "{nonsense}");
            }

            // Silent: the query after a change is not answered.
            server.command("hang on");
            server.command("sink one vol=42");
            wait("hidden", &client, none).await;
            server.command("hang off");
            wait("answer", &client, at(42)).await;

            // Nor does a reply to nothing count as one.
            server.command("hang on");
            server.command("sink one vol=43");
            let until = Instant::now() + Duration::from_secs(10);
            while client.borrow().sink().is_some() {
                assert!(Instant::now() < until, "the deadline was put off");
                server.command("unknown");
                runtime.sleep(Duration::from_millis(100)).await;
            }
            server.command("hang off");
            wait("answer again", &client, at(43)).await;

            server.command("stop");
            wait("no server", &client, none).await;
            runtime.sleep(Duration::from_millis(300)).await;
            server.command("start");
            wait("server again", &client, at(43)).await;
            assert_eq!(server.writes(), Vec::<String>::new());
        })
        .await;
    });
}

#[test]
fn writes_one_at_a_time_and_keeps_the_balance() {
    let fake = Fake::new();
    let socket = fake.file("pulse");
    let server = Server::start(&socket);
    server.command("sink one vol=40,20");
    server.command("default one");
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        let client = RefCell::new(Client::new(&runtime, Some(socket.clone()), timing()));
        drive(&client, async {
            wait("sink", &client, at(40)).await;
            // The server takes its time: further notches wait, and only the last is sent.
            server.command("hold on");
            for _ in 0..10 {
                client.borrow_mut().scroll(-1, 5, 100);
                runtime.sleep(Duration::from_millis(5)).await;
                assert!(client.borrow().sink().unwrap().percent() >= 45);
            }
            assert_eq!(client.borrow().sink().unwrap().percent(), 90);
            assert_eq!(server.writes(), ["volume one 45,23"]);
            server.command("hold off");
            runtime.sleep(Duration::from_millis(100)).await;
            assert_eq!(server.writes(), ["volume one 45,23", "volume one 90,45"]);
            assert_eq!(client.borrow().sink().unwrap().percent(), 90);

            client.borrow_mut().toggle_mute();
            wait("muted", &client, |s| s.is_some_and(|s| s.muted)).await;
            runtime.sleep(Duration::from_millis(50)).await;
            assert_eq!(server.writes().last().unwrap(), "mute one 1");

            // Refused: the server's word stands.
            server.command("refuse on");
            client.borrow_mut().scroll(1, 5, 100);
            wait("refused", &client, at(90)).await;
            assert_eq!(server.writes().len(), 4);
        })
        .await;
    });
}

/// A session of a bar with only the volume, at the top of the bar.
fn bar(fake: Fake, config: &str) -> Session {
    let popups = Popups {
        config,
        version: None,
    };
    Session::start_all(false, false, None, fake, popups)
}

/// The height of the middle of the volume.
const MIDDLE_Y: u32 = 12;

#[test]
fn a_running_bar_shows_the_volume_and_obeys_the_mouse() {
    let mut fake = Fake::new();
    let socket = fake.file("pulse");
    let log = fake.file("mixer");
    fake.set_env("PULSE_SERVER", &format!("unix:{}", socket.display()));
    fake.set_env("PATH", "/usr/bin:/bin");
    let server = Server::start(&socket);
    server.command("sink one vol=95,95");
    server.command("default one");
    // Not yet there, so that its appearance is a drawing of its own.
    server.command("stop");
    let config = format!(
        "[panel]\nitems = [\"volume\"]\n[volume]\ncommand = 'echo mixer >> {}'\n",
        log.display()
    );
    let mut session = bar(fake, &config);
    let surface = session.surface;
    session.drain();
    server.command("start");
    // Drawn again once the volume is known.
    session.until(surface, 6);
    session.drain();

    session.over_y(MIDDLE_Y);
    let wheel = |session: &mut Session, notches: i32| {
        session.pointer(9, &[0, (120 * notches) as u32]);
        session.pointer(4, &[0, 0, (15 * notches * 256) as u32]);
        session.frame();
    };
    wheel(&mut session, -1);
    assert_eq!(server.wait_writes(1), ["volume one 100,100"]);
    // At the maximum: nothing more is asked.
    wheel(&mut session, -1);
    wheel(&mut session, 2);
    assert_eq!(server.wait_writes(2)[1], "volume one 90,90");
    for (button, pressed) in [(MIDDLE, true), (MIDDLE, false)] {
        session.button(button, pressed);
    }
    assert_eq!(server.wait_writes(3)[2], "mute one 1");
    session.button(LEFT, true);
    session.button(LEFT, false);
    let deadline = Instant::now() + Duration::from_secs(10);
    while std::fs::read_to_string(&log).unwrap_or_default() != "mixer\n" {
        assert!(Instant::now() < deadline, "the mixer did not run");
        std::thread::sleep(Duration::from_millis(10));
    }
    // The server goes: the bar draws itself without the volume, and runs on.
    session.drain();
    server.command("stop");
    session.until(surface, 6);
    session.drain();
    server.command("start");
    session.until(surface, 6);
    assert_eq!(server.writes().len(), 3);
    event(&mut session.peer, session.pointer, 1, &[3, surface]);
    session.end();
}

#[test]
fn a_bar_without_the_item_does_not_connect() {
    let mut fake = Fake::new();
    let socket = fake.file("pulse");
    fake.set_env("PULSE_SERVER", &format!("unix:{}", socket.display()));
    let server = Server::start(&socket);
    let mut session = bar(fake, "[panel]\nitems = [\"clock\"]\n");
    session.drain();
    assert_eq!(server.accepted(), 0);
    session.end();
}
