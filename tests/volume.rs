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
use specbar::volume::client::{Client, Timing, Want};
use specbar::volume::{Device, Kind, protocol};
use zruntime::SharedRuntime;

const ITEM: Want = Want {
    output: true,
    recording: false,
    panel: false,
    input: false,
};
const PANEL: Want = Want {
    output: true,
    recording: false,
    panel: true,
    input: false,
};
const MICROPHONE: Want = Want {
    output: false,
    recording: true,
    panel: false,
    input: false,
};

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
async fn wait(what: &str, client: &RefCell<Client>, done: impl Fn(Option<&Device>) -> bool) {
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

fn at(percent: u32) -> impl Fn(Option<&Device>) -> bool {
    move |sink| sink.is_some_and(|s| s.percent() == percent)
}

/// Notches of the wheel on the default output.
fn scroll(client: &RefCell<Client>, notches: i32) {
    client.borrow_mut().change(|state| {
        let sink = state.default_device(Kind::Output).unwrap();
        state.scroll(Kind::Output, sink.index, notches, 5, 100);
    });
}

fn none(sink: Option<&Device>) -> bool {
    sink.is_none()
}

#[test]
fn follows_the_server_through_changes_nonsense_and_absence() {
    let fake = Fake::new();
    let socket = fake.file("pulse");
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        // Not there yet when the bar starts.
        let client = RefCell::new(Client::new(&runtime, Some(socket.clone()), ITEM, timing()));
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
        let client = RefCell::new(Client::new(&runtime, Some(socket.clone()), ITEM, timing()));
        drive(&client, async {
            wait("sink", &client, at(40)).await;
            // The server takes its time: further notches wait, and only the last is sent.
            server.command("hold on");
            for _ in 0..10 {
                scroll(&client, -1);
                runtime.sleep(Duration::from_millis(5)).await;
                assert!(client.borrow().sink().unwrap().percent() >= 45);
            }
            assert_eq!(client.borrow().sink().unwrap().percent(), 90);
            assert_eq!(server.writes(), ["volume one 45,23"]);
            server.command("hold off");
            runtime.sleep(Duration::from_millis(100)).await;
            assert_eq!(server.writes(), ["volume one 45,23", "volume one 90,45"]);
            assert_eq!(client.borrow().sink().unwrap().percent(), 90);

            client.borrow_mut().change(|state| {
                let sink = state.default_device(Kind::Output).unwrap();
                state.set_mute(Kind::Output, sink.index, true);
            });
            wait("muted", &client, |s| s.is_some_and(|s| s.muted)).await;
            runtime.sleep(Duration::from_millis(50)).await;
            assert_eq!(server.writes().last().unwrap(), "mute one 1");

            // Refused: the server's word stands.
            server.command("refuse on");
            scroll(&client, 1);
            wait("refused", &client, at(90)).await;
            assert_eq!(server.writes().len(), 4);
        })
        .await;
    });
}

/// Waits until `done`.
async fn until(what: &str, client: &RefCell<Client>, done: impl Fn(&Client) -> bool) {
    let runtime = SharedRuntime::current().unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(&client.borrow()) {
        assert!(Instant::now() < deadline, "no {what}");
        runtime.sleep(Duration::from_millis(5)).await;
    }
}

/// The writes, once there are `count` of them, while the client is polled.
async fn written(server: &Server, client: &RefCell<Client>, count: usize) -> Vec<String> {
    until("writes", client, |_| server.writes().len() >= count).await;
    server.writes()
}

fn names(client: &Client, kind: Kind) -> Vec<String> {
    let devices = client.state().devices(kind);
    let name = |d: &Device| String::from_utf8_lossy(&d.name).into_owned();
    devices.iter().map(name).collect()
}

fn default_name(client: &Client, kind: Kind) -> Option<String> {
    let device = client.state().default_device(kind)?;
    Some(String::from_utf8_lossy(&device.name).into_owned())
}

fn recorders(client: &Client) -> Vec<String> {
    client.state().recorders().map(|r| r.name.clone()).collect()
}

fn index(client: &Client, kind: Kind, name: &str) -> u32 {
    let devices = client.state().devices(kind);
    let found = devices.iter().find(|d| d.name == name.as_bytes());
    found.expect("a device").index
}

fn devices_and_streams(server: &Server) {
    for line in [
        "sink speakers vol=50",
        "sink headset vol=30",
        "default speakers",
        "source speakers.monitor monitor=1",
        "source mic vol=80",
        "source webcam vol=60",
        "input mic",
        "play 100 speakers",
        "play 101 headset",
        "play 102 speakers server",
        "record 200 mic app=Caller",
        "record 201 speakers.monitor app=Visualizer",
        "record 202 mic meter=1 app=Mixer",
    ] {
        server.command(line);
    }
}

#[test]
fn the_panel_is_told_of_every_device_and_asked_no_more_once_closed() {
    let fake = Fake::new();
    let socket = fake.file("pulse");
    let server = Server::start(&socket);
    devices_and_streams(&server);
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        let client = RefCell::new(Client::new(&runtime, Some(socket.clone()), ITEM, timing()));
        drive(&client, async {
            wait("sink", &client, at(50)).await;
            assert_eq!(server.lists(), Vec::<u32>::new());
            client.borrow_mut().set_want(PANEL);
            until("lists", &client, |c| {
                names(c, Kind::Output) == ["speakers", "headset"]
                    && names(c, Kind::Input) == ["mic", "webcam"]
            })
            .await;
            assert_eq!(
                default_name(&client.borrow(), Kind::Input).as_deref(),
                Some("mic")
            );
            // Plugged in, changed and removed while it is open.
            server.command("sink usb vol=20");
            until("plugged", &client, |c| names(c, Kind::Output).len() == 3).await;
            server.command("source mic mute=1");
            until("muted", &client, |c| {
                c.state()
                    .default_device(Kind::Input)
                    .is_some_and(|d| d.muted)
            })
            .await;
            server.command("remove usb");
            server.command("remove webcam");
            until("removed", &client, |c| {
                names(c, Kind::Output).len() == 2 && names(c, Kind::Input) == ["mic"]
            })
            .await;

            client.borrow_mut().set_want(ITEM);
            until("closed", &client, |c| names(c, Kind::Input).is_empty()).await;
            let asked = server.lists().len();
            // Neither events of inputs nor of streams lead to anything.
            server.command("source mic vol=10");
            server.command("play 103 speakers");
            runtime.sleep(Duration::from_millis(100)).await;
            assert_eq!(server.lists().len(), asked);
            let mask = protocol::MASK_SINK | protocol::MASK_SERVER;
            let all = mask | protocol::MASK_SOURCE;
            assert_eq!(server.masks(), [mask, all, mask]);
            assert_eq!(server.accepted(), 1);
        })
        .await;
    });
}

#[test]
fn a_chosen_device_becomes_the_default_and_the_programs_streams_move() {
    let fake = Fake::new();
    let socket = fake.file("pulse");
    let server = Server::start(&socket);
    devices_and_streams(&server);
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        let client = RefCell::new(Client::new(&runtime, Some(socket.clone()), PANEL, timing()));
        drive(&client, async {
            until("lists", &client, |c| names(c, Kind::Input).len() == 2).await;
            let headset = index(&client.borrow(), Kind::Output, "headset");
            client.borrow_mut().change(|state| {
                state.choose(Kind::Output, headset);
            });
            assert_eq!(
                default_name(&client.borrow(), Kind::Output).as_deref(),
                Some("headset")
            );
            // Not the stream that is there already, nor the server's own.
            assert_eq!(
                written(&server, &client, 2).await,
                ["default headset", "move play 100 headset"]
            );

            let webcam = index(&client.borrow(), Kind::Input, "webcam");
            client.borrow_mut().change(|state| {
                state.choose(Kind::Input, webcam);
            });
            // Not what records the monitor, nor the meter.
            written(&server, &client, 4).await;
            runtime.sleep(Duration::from_millis(100)).await;
            assert_eq!(
                server.writes()[2..],
                ["default-input webcam", "move record 200 webcam"]
            );

            // Refused: nothing moves, and the default is as it was.
            server.command("refuse on");
            let speakers = index(&client.borrow(), Kind::Output, "speakers");
            client.borrow_mut().change(|state| {
                state.choose(Kind::Output, speakers);
            });
            written(&server, &client, 5).await;
            until("the old default", &client, |c| {
                default_name(c, Kind::Output).as_deref() == Some("headset")
            })
            .await;
            runtime.sleep(Duration::from_millis(100)).await;
            assert_eq!(server.writes().len(), 5);
        })
        .await;
    });
}

#[test]
fn a_slider_held_over_a_slow_server_sends_the_last_value_only() {
    let fake = Fake::new();
    let socket = fake.file("pulse");
    let server = Server::start(&socket);
    devices_and_streams(&server);
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        let client = RefCell::new(Client::new(&runtime, Some(socket.clone()), PANEL, timing()));
        drive(&client, async {
            until("lists", &client, |c| names(c, Kind::Input).len() == 2).await;
            let mic = index(&client.borrow(), Kind::Input, "mic");
            server.command("hold on");
            for percent in (0..=40).rev() {
                client
                    .borrow_mut()
                    .change(|state| state.set_percent(Kind::Input, mic, percent));
                runtime.sleep(Duration::from_millis(2)).await;
                // Events of the old value do not move it back.
                server.command("sink usb vol=20");
                let shown = client.borrow().state().device(Kind::Input, mic);
                assert_eq!(shown.unwrap().percent(), percent);
            }
            assert_eq!(server.writes(), ["volume mic 40"]);
            server.command("hold off");
            assert_eq!(written(&server, &client, 2).await[1], "volume mic 0");
            runtime.sleep(Duration::from_millis(100)).await;
            assert_eq!(server.writes().len(), 2);

            // A device that goes takes what was still to be sent of it along.
            server.command("hold on");
            client
                .borrow_mut()
                .change(|state| state.set_percent(Kind::Input, mic, 30));
            written(&server, &client, 3).await;
            client
                .borrow_mut()
                .change(|state| state.set_percent(Kind::Input, mic, 35));
            server.command("remove mic");
            until("gone", &client, |c| names(c, Kind::Input) == ["webcam"]).await;
            server.command("hold off");
            runtime.sleep(Duration::from_millis(100)).await;
            assert_eq!(server.writes().len(), 3);
        })
        .await;
    });
}

#[test]
fn what_records_is_followed_also_from_an_old_server() {
    let fake = Fake::new();
    let socket = fake.file("pulse");
    let server = Server::start(&socket);
    server.command("version 13");
    devices_and_streams(&server);
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        let client = RefCell::new(Client::new(
            &runtime,
            Some(socket.clone()),
            MICROPHONE,
            timing(),
        ));
        drive(&client, async {
            until("recorder", &client, |c| recorders(c) == ["Caller"]).await;
            server.command("record 203 webcam app=Second");
            until("second", &client, |c| recorders(c) == ["Caller", "Second"]).await;
            server.command("end 200");
            server.command("end 203");
            until("none", &client, |c| recorders(c).is_empty()).await;
            // Outputs are of no interest to it.
            assert!(
                server
                    .lists()
                    .iter()
                    .all(|l| *l != protocol::GET_SINK_INFO_LIST)
            );
            assert_eq!(client.borrow().sink(), None);

            // A list cut short ends the connection, not the client.
            server.command("badlist");
            server.command("record 204 mic app=Again");
            until("again", &client, |c| recorders(c) == ["Again"]).await;
            assert_eq!(server.accepted(), 2);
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
