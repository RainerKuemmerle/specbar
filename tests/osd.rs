//! The on-screen display of a running bar, against a made-up compositor, sound server and
//! backlight. The machine's are never touched.

#[path = "common/backlight.rs"]
mod backlight;
#[path = "common/bus.rs"]
mod bus;
mod common;
#[path = "common/pulse.rs"]
mod pulse;
#[path = "common/upower.rs"]
mod upower;

use std::cell::RefCell;
use std::future::{Future, poll_fn};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::task::Poll;
use std::time::{Duration, Instant};

use backlight::{Sys, logind};
use bus::Bus;
use common::ipc::{Ipc, OK};
use common::session::{LEFT, MIDDLE, Popups, REGISTRY, Request, Session};
use common::{Fake, event, threads_and_sleeps};
use pulse::Server;
use specbar::volume::protocol;
use upower::UPower;
use zbus::connection;
use zruntime::SharedRuntime;

// Requests.
const DESTROY: u16 = 0;
const ATTACH: u16 = 1;
const SET_INPUT_REGION: u16 = 5;
const COMMIT: u16 = 6;
const SET_SIZE: u16 = 0;
const SET_ANCHOR: u16 = 1;
const SET_MARGIN: u16 = 3;
const DESTROY_LAYER: u16 = 7;

/// A long time, for tests that do not wait for the display to go.
const STAYS: &str = "timeout = 60000\n";

fn config(items: &str, osd: &str) -> String {
    format!("[panel]\nitems = [{items}]\n[osd]\n{osd}")
}

/// A sound server with two outputs and a microphone.
fn server(fake: &mut Fake) -> Server {
    let socket = fake.file("pulse");
    let server = Server::start(&socket);
    for line in [
        "sink one vol=50",
        "sink two vol=30",
        "default one",
        "source mic vol=80",
        "input mic",
    ] {
        server.command(line);
    }
    fake.set_env("PULSE_SERVER", &format!("unix:{}", socket.display()));
    server
}

fn start(fake: Fake, config: &str) -> Session {
    let popups = Popups {
        config,
        version: None,
    };
    Session::start_all(false, false, None, fake, popups)
}

/// Waits until the server has `count` clients that have been told everything.
fn subscribed(session: &mut Session, server: &Server, accepted: u64) {
    let until = Instant::now() + Duration::from_secs(20);
    while server.accepted() < accepted || server.subscribers() == 0 {
        assert!(Instant::now() < until, "not subscribed");
        std::thread::sleep(Duration::from_millis(5));
    }
    nothing(session);
}

/// Until a device that is new is no longer thought to be given its stored level.
fn settled() {
    std::thread::sleep(Duration::from_millis(2100));
}

/// The display's surface.
#[derive(Debug)]
struct Osd {
    surface: u32,
    layer: u32,
    /// What was asked of them before the first configure.
    setup: Vec<Request>,
    /// The output that was asked for.
    output: u32,
}

fn made(session: &Session, request: &Request) -> bool {
    (request.0, request.1) == (session.layer_shell, 0)
}

/// No display is made, and nothing is drawn on `shown`.
fn quiet(session: &mut Session, shown: Option<&Osd>) {
    std::thread::sleep(Duration::from_millis(300));
    for request in session.drain() {
        assert!(!made(session, &request), "a display appeared");
        if let Some(osd) = shown {
            assert_ne!(request.0, osd.surface, "the display changed: {request:?}");
            assert_ne!(request.0, osd.layer, "the display changed: {request:?}");
        }
    }
}

fn nothing(session: &mut Session) {
    quiet(session, None);
}

/// Waits for the display, configures it and waits until it is drawn.
fn appears(session: &mut Session) -> Osd {
    let mut setup = Vec::new();
    let (layer, surface, output) = loop {
        let next = session.read();
        if made(session, &next) {
            // The new id, the surface, the output, the overlay layer and the namespace.
            assert_eq!(next.2[3], 3, "not on the overlay layer");
            break (next.2[0], next.2[1], next.2[2]);
        }
        setup.push(next);
    };
    loop {
        let next = session.read();
        if (next.0, next.1) == (surface, COMMIT) {
            break;
        }
        setup.push(next);
    }
    // So that its buffers are released as the bar's are.
    session.popup_surfaces.push(surface);
    event(&mut session.peer, layer, 0, &[9, 0, 0]);
    let osd = Osd {
        surface,
        layer,
        setup,
        output,
    };
    redrawn(session, &osd);
    osd
}

/// Waits until the display is drawn again, on the surface that it has.
fn redrawn(session: &mut Session, osd: &Osd) {
    let mut attached = false;
    loop {
        let next = session.read();
        assert!(!made(session, &next), "a second display");
        assert_ne!((next.0, next.1), (osd.layer, DESTROY_LAYER), "gone");
        attached |= (next.0, next.1) == (osd.surface, ATTACH) && next.2[0] != 0;
        if attached && (next.0, next.1) == (osd.surface, COMMIT) {
            break;
        }
    }
    for buffer in session.buffers.drain(..) {
        event(&mut session.peer, buffer, 0, &[]);
    }
}

/// Waits until the display is destroyed, surface and all.
fn goes(session: &mut Session, osd: &Osd) {
    session.until(osd.layer, DESTROY_LAYER);
    session.until(osd.surface, DESTROY);
}

impl Osd {
    fn asked(&self, object: u32, opcode: u16) -> &[u32] {
        let found = self.setup.iter().find(|r| (r.0, r.1) == (object, opcode));
        &found.expect("not asked").2
    }
}

#[test]
fn it_is_off_by_default_and_asks_the_server_for_no_more() {
    let mut fake = Fake::new();
    let server = server(&mut fake);
    let mut session = start(fake, "[panel]\nitems = [\"volume\"]\n");
    subscribed(&mut session, &server, 1);
    settled();
    server.command("sink one vol=60 mute=1");
    server.command("source mic mute=1");
    nothing(&mut session);
    assert_eq!(
        server.masks(),
        [protocol::MASK_SINK | protocol::MASK_SERVER]
    );
    session.end();
}

#[test]
fn a_level_that_is_restored_late_is_not_shown() {
    let mut fake = Fake::new();
    let server = server(&mut fake);
    let table = format!("show = [\"volume\", \"microphone\"]\n{STAYS}");
    let mut session = start(fake, &config("", &table));
    // As at login: the devices are there, and are then given what was stored.
    subscribed(&mut session, &server, 1);
    server.command("sink one vol=30 mute=1");
    server.command("source mic mute=1");
    nothing(&mut session);
    settled();
    nothing(&mut session);
    server.command("sink one vol=35");
    appears(&mut session);
    session.end();
}

#[test]
fn it_appears_for_changes_from_elsewhere_without_any_item() {
    let mut fake = Fake::new();
    let server = server(&mut fake);
    let osd_table = format!("show = [\"volume\", \"microphone\"]\n{STAYS}");
    let mut session = start(fake, &config("", &osd_table));
    // Neither at the start nor for the same again.
    subscribed(&mut session, &server, 1);
    settled();
    server.command("sink one vol=50");
    server.command("source mic mute=0");
    nothing(&mut session);
    // Only the two devices are asked for, no lists and no streams.
    let mask = protocol::MASK_SERVER | protocol::MASK_SINK | protocol::MASK_SOURCE;
    assert_eq!(server.masks(), [mask]);
    assert_eq!(server.lists(), Vec::<u32>::new());

    server.command("sink one vol=60");
    let osd = appears(&mut session);
    assert_eq!(osd.output, 0, "the compositor chooses");
    assert_eq!(osd.asked(osd.layer, SET_SIZE), [280, 44]);
    assert_eq!(osd.asked(osd.layer, SET_ANCHOR), [2], "bottom");
    assert_eq!(osd.asked(osd.layer, SET_MARGIN), [60; 4]);
    // An empty region: a new one to which nothing is added.
    let region = osd.asked(osd.surface, SET_INPUT_REGION)[0];
    assert_ne!(region, 0);
    let of_region: Vec<u16> = osd
        .setup
        .iter()
        .filter(|r| r.0 == region)
        .map(|r| r.1)
        .collect();
    assert_eq!(of_region, [DESTROY]);
    // No exclusive zone and no keyboard: neither is asked for.
    assert!(
        !osd.setup
            .iter()
            .any(|r| r.0 == osd.layer && [2, 4].contains(&r.1))
    );

    // Another level, mute and the microphone's mute change the one display.
    server.command("sink one vol=70");
    redrawn(&mut session, &osd);
    server.command("sink one mute=1");
    redrawn(&mut session, &osd);
    server.command("source mic mute=1");
    redrawn(&mut session, &osd);
    // Not the microphone's level, nor another default device.
    session.drain();
    server.command("source mic vol=20");
    server.command("default two");
    quiet(&mut session, Some(&osd));
    settled();
    server.command("sink two vol=35");
    redrawn(&mut session, &osd);
    assert_eq!(server.writes(), Vec::<String>::new());
    session.end();
}

#[test]
fn it_goes_by_itself_and_neither_a_reconnect_nor_a_reload_brings_it() {
    let mut fake = Fake::new();
    let server = server(&mut fake);
    let table = "show = [\"volume\"]\ntimeout = 400\n";
    let mut session = start(fake, &config("", table));
    subscribed(&mut session, &server, 1);
    settled();
    let shown = Instant::now();
    server.command("sink one vol=60");
    let osd = appears(&mut session);
    goes(&mut session, &osd);
    assert!(shown.elapsed() >= Duration::from_millis(400));
    assert!(shown.elapsed() < Duration::from_secs(5));

    // Changed while the server is away: only remembered when it is back.
    server.command("stop");
    server.command("sink one vol=80 mute=1");
    server.command("start");
    subscribed(&mut session, &server, 2);
    settled();
    nothing(&mut session);

    session.save(&config("", &format!("{table}margin = 10\n")));
    nothing(&mut session);
    // And what appears now is as the file says.
    server.command("sink one mute=0");
    let osd = appears(&mut session);
    assert_eq!(osd.asked(osd.layer, SET_MARGIN), [10; 4]);

    // A reload ends one that is up, and a further source starts quietly.
    let both = "show = [\"volume\", \"microphone\"]\n";
    session.save(&config("", &format!("{both}{STAYS}")));
    goes(&mut session, &osd);
    nothing(&mut session);
    settled();
    server.command("source mic mute=1");
    let osd = appears(&mut session);
    // Turned off, nothing appears.
    session.save(&config("", "show = []\n"));
    goes(&mut session, &osd);
    server.command("sink one vol=20");
    nothing(&mut session);
    session.end();
}

#[test]
fn a_closed_surface_and_a_gone_output_break_nothing() {
    let mut fake = Fake::new();
    let server = server(&mut fake);
    let table =
        format!("show = [\"volume\"]\nmonitor = \"TEST-1\"\nposition = \"center\"\n{STAYS}");
    let mut session = start(fake, &config("", &table));
    let output = session.output;
    session.describe(output, "TEST-1", "Test Monitor 1");
    subscribed(&mut session, &server, 1);
    settled();
    server.command("sink one vol=60");
    let osd = appears(&mut session);
    assert_eq!(osd.output, output);
    assert_eq!(osd.asked(osd.layer, SET_ANCHOR), [0]);

    event(&mut session.peer, osd.layer, 1, &[]);
    goes(&mut session, &osd);
    nothing(&mut session);
    server.command("sink one vol=70");
    let osd = appears(&mut session);
    // The output goes, and the bar's with it.
    event(&mut session.peer, REGISTRY, 1, &[session.output_name]);
    goes(&mut session, &osd);
    // Without it the compositor chooses.
    server.command("sink one vol=80");
    let osd = appears(&mut session);
    assert_eq!(osd.output, 0);
    session.end();
}

#[test]
fn what_is_done_on_the_bar_is_not_shown_again() {
    let mut fake = Fake::new();
    let server = server(&mut fake);
    let table = format!("show = [\"volume\"]\n{STAYS}");
    let mut session = start(fake, &config("\"volume\"", &table));
    subscribed(&mut session, &server, 1);
    settled();
    // A notch up on the item, then the middle button, which mutes.
    session.over_y(12);
    session.pointer(9, &[0, (-120_i32) as u32]);
    session.pointer(4, &[0, 0, (-15 * 256_i32) as u32]);
    session.frame();
    assert_eq!(server.wait_writes(1), ["volume one 55"]);
    nothing(&mut session);
    session.button(MIDDLE, true);
    session.button(MIDDLE, false);
    assert_eq!(server.wait_writes(2)[1], "mute one 1");
    nothing(&mut session);
    // From elsewhere it is shown, also while the server still owes the answer to the bar's own
    // change of the level.
    server.command("hold on");
    session.over_y(12);
    session.pointer(9, &[0, (-120_i32) as u32]);
    session.pointer(4, &[0, 0, (-15 * 256_i32) as u32]);
    session.frame();
    assert_eq!(server.wait_writes(3)[2], "volume one 60");
    server.command("sink one mute=0");
    let osd = appears(&mut session);
    server.command("hold off");
    quiet(&mut session, Some(&osd));
    server.command("sink one vol=20");
    redrawn(&mut session, &osd);
    session.end();
}

#[test]
fn the_brightness_is_shown_without_its_item_and_the_sound_server_is_left_alone() {
    let sys = Sys::new("osd-backlight");
    sys.device("made_up", "raw", 500, 1000);
    let mut fake = Fake::new();
    let server = server(&mut fake);
    fake.set_env("SPECBAR_BACKLIGHT_DIR", sys.0.to_str().unwrap());
    let table = format!("show = [\"brightness\"]\n{STAYS}");
    let mut session = start(fake, &config("", &table));
    nothing(&mut session);
    sys.set("made_up", 500);
    nothing(&mut session);
    sys.set("made_up", 800);
    let osd = appears(&mut session);
    sys.set("made_up", 900);
    redrawn(&mut session, &osd);
    assert_eq!(server.accepted(), 0);
    session.end();
}

#[test]
fn the_brightness_set_on_the_bar_is_not_shown_again() {
    let Some(bus) = Bus::new() else {
        return;
    };
    let sys = Sys::new("osd-wheel");
    sys.device("made_up", "raw", 500, 1000);
    let dir = sys.0.clone();
    let address = bus.address();
    let (named, ready) = std::sync::mpsc::channel();
    let service = std::thread::spawn({
        let (dir, address) = (dir.clone(), address.clone());
        move || {
            // Its own handle on the directory, which must not remove it.
            let sys = std::mem::ManuallyDrop::new(Sys(dir));
            zruntime::block_on(async {
                let service = connection::Builder::address(address.as_str())
                    .build()
                    .await
                    .unwrap();
                service
                    .request_name("org.freedesktop.login1")
                    .await
                    .unwrap();
                named.send(()).unwrap();
                logind(&service, &sys, &RefCell::default(), false).await;
            });
        }
    });
    ready.recv().unwrap();

    let mut fake = Fake::new();
    fake.set_env("DBUS_SYSTEM_BUS_ADDRESS", &address);
    fake.set_env("SPECBAR_BACKLIGHT_DIR", dir.to_str().unwrap());
    let table = format!("show = [\"brightness\"]\n{STAYS}");
    let mut session = start(fake, &config("\"brightness\"", &table));
    nothing(&mut session);
    // Two notches up.
    session.wheel_at(12, -2);
    let until = Instant::now() + Duration::from_secs(10);
    let file = dir.join("made_up/brightness");
    while std::fs::read_to_string(&file).unwrap().trim() != "600" {
        assert!(Instant::now() < until, "not set");
        std::thread::sleep(Duration::from_millis(10));
    }
    nothing(&mut session);
    // A key of the keyboard's afterwards is.
    sys.set("made_up", 300);
    appears(&mut session);
    session.end();
    drop(bus);
    service.join().unwrap();
}

#[test]
fn a_display_that_is_gone_leaves_nothing_that_wakes() {
    let sys = Sys::new("osd-idle");
    sys.device("made_up", "raw", 500, 1000);
    let mut fake = Fake::new();
    let server = server(&mut fake);
    fake.set_env("SPECBAR_BACKLIGHT_DIR", sys.0.to_str().unwrap());
    let table = "show = [\"volume\", \"microphone\", \"brightness\"]\ntimeout = 200\n";
    let mut session = start(fake, &config("", table));
    subscribed(&mut session, &server, 1);
    settled();
    server.command("sink one vol=60");
    let osd = appears(&mut session);
    goes(&mut session, &osd);
    session.drain();
    std::thread::sleep(Duration::from_millis(300));
    let processes = [session.bar.0.id(), session.bar.pid()];
    let before = processes.map(threads_and_sleeps);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(processes.map(threads_and_sleeps), before);
    assert_eq!(before.map(|b| b.0), [1, 1], "threads");
    session.end();
}

/// A made-up UPower on a bus of its own, in a thread of its own.
struct Power {
    lines: mpsc::Sender<String>,
    reads: Arc<AtomicUsize>,
    service: std::thread::JoinHandle<()>,
    bus: Bus,
}

impl Power {
    /// One that has been told `lines`; `None` without `dbus-daemon`.
    fn start(fake: &mut Fake, lines: &[&str]) -> Option<Self> {
        let bus = Bus::new()?;
        fake.set_env("DBUS_SYSTEM_BUS_ADDRESS", &bus.address());
        // So that a command of the battery's is found.
        fake.set_env("PATH", "/usr/bin:/bin");
        let address = bus.address();
        let (sender, commands) = mpsc::channel::<String>();
        for line in lines {
            sender.send((*line).to_owned()).unwrap();
        }
        let reads = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&reads);
        let (named, ready) = mpsc::channel();
        let service = std::thread::spawn(move || {
            zruntime::block_on(async {
                let upower = UPower::new(&address).await.unwrap();
                while let Ok(line) = commands.try_recv() {
                    upower.command(&line).await.unwrap();
                }
                upower.appear().await.unwrap();
                named.send(()).unwrap();
                let runtime = SharedRuntime::current().unwrap();
                let mut serve = pin!(upower.serve());
                let mut told = pin!(async {
                    loop {
                        match commands.try_recv() {
                            Ok(line) => upower.command(&line).await.unwrap(),
                            Err(mpsc::TryRecvError::Disconnected) => break,
                            Err(_) => runtime.sleep(Duration::from_millis(5)).await,
                        }
                    }
                });
                poll_fn(|cx| {
                    if told.as_mut().poll(cx).is_ready() {
                        return Poll::Ready(());
                    }
                    let _ = serve.as_mut().poll(cx);
                    counted.store(upower.reads.get(), Ordering::SeqCst);
                    Poll::Pending
                })
                .await;
            });
        });
        ready.recv().unwrap();
        Some(Self {
            lines: sender,
            reads,
            service,
            bus,
        })
    }

    fn say(&self, line: &str) {
        self.lines.send(line.to_owned()).unwrap();
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    /// Waits until the bar has asked more than `before` times, and has had the answers.
    fn read_since(&self, before: usize) {
        let until = Instant::now() + Duration::from_secs(20);
        while self.reads() <= before {
            assert!(Instant::now() < until, "UPower is not asked");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(300));
    }

    /// Says `line` and waits until the bar has read what there is.
    fn say_read(&self, line: &str) {
        let before = self.reads();
        self.say(line);
        self.read_since(before);
    }

    fn end(self) {
        drop(self.lines);
        self.service.join().unwrap();
        drop(self.bus);
    }
}

const ON_BATTERY: [&str; 2] = ["set BAT0 percentage=60 state=2", "ac off"];

#[test]
fn the_mains_coming_and_going_is_shown_once_with_what_follows_at_once() {
    let mut fake = Fake::new();
    let Some(power) = Power::start(&mut fake, &ON_BATTERY) else {
        return;
    };
    let table = "show = [\"power\"]\ntimeout = 1500\n";
    let mut session = start(fake, &config("", table));
    power.read_since(0);
    // Not at the start.
    nothing(&mut session);

    // UPower tells one property after the other: one display, drawn once.
    power.say("ac on");
    power.say("set BAT0 state=1");
    let shown = Instant::now();
    let osd = appears(&mut session);
    quiet(&mut session, Some(&osd));
    // What comes later is drawn, without the time starting over.
    power.say("set BAT0 percentage=61");
    redrawn(&mut session, &osd);
    goes(&mut session, &osd);
    assert!(shown.elapsed() < Duration::from_millis(2900), "{shown:?}");
    // Gone, it stays gone whatever the battery says.
    power.say_read("set BAT0 percentage=62 state=4");
    nothing(&mut session);

    power.say("ac off");
    let osd = appears(&mut session);
    goes(&mut session, &osd);
    session.end();
    power.end();
}

#[test]
fn nothing_but_a_change_of_the_mains_shows_the_power() {
    let mut fake = Fake::new();
    let Some(power) = Power::start(&mut fake, &ON_BATTERY) else {
        return;
    };
    let table = format!("show = [\"power\"]\n{STAYS}");
    let mut session = start(fake, &config("", &table));
    power.read_since(0);
    for line in [
        "set BAT0 percentage=9",
        "set BAT0 state=1",
        "set BAT1 percentage=30",
        "remove BAT1",
        "set BAT0 state=2",
    ] {
        power.say_read(line);
        nothing(&mut session);
    }
    // There and back before it is settled.
    power.say("ac on");
    power.say("ac off");
    nothing(&mut session);
    // Changed while UPower was away.
    power.say("vanish");
    nothing(&mut session);
    power.say("ac on");
    power.say_read("appear");
    nothing(&mut session);
    // A file read again, and the next change is one.
    session.save(&config("", &format!("{table}margin = 10\n")));
    nothing(&mut session);
    let before = power.reads();
    power.say("ac off");
    let osd = appears(&mut session);
    assert_eq!(osd.asked(osd.layer, SET_MARGIN), [10; 4]);
    // Over the connection that there was.
    assert_eq!(power.reads(), before + 1);
    session.end();
    power.end();
}

#[test]
fn a_machine_without_a_battery_shows_nothing() {
    let mut fake = Fake::new();
    let Some(power) = Power::start(&mut fake, &["ac off"]) else {
        return;
    };
    let table = format!("show = [\"power\"]\n{STAYS}");
    let mut session = start(fake, &config("", &table));
    power.read_since(0);
    power.say_read("ac on");
    nothing(&mut session);
    power.say_read("ac off");
    nothing(&mut session);
    // Nor for the battery that appears with the change.
    power.say("ac on");
    power.say_read("set BAT0 state=1");
    nothing(&mut session);
    session.end();
    power.end();
}

#[test]
fn the_display_alone_runs_no_command_and_the_item_brings_them() {
    let mut fake = Fake::new();
    let low = ["set BAT0 percentage=5 state=2", "ac off"];
    let Some(power) = Power::start(&mut fake, &low) else {
        return;
    };
    let log = fake.file("commands");
    let run = |word: &str| format!("'echo {word} >> {}'", log.display());
    let battery = format!(
        "[battery]\nlow_command = {}\nac_connected_command = {}\nac_disconnected_command = {}\n",
        run("low"),
        run("on"),
        run("off"),
    );
    let table = format!("show = [\"power\"]\ntimeout = 300\n{battery}");
    let words = |log: &PathBuf, count: usize| {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let text = std::fs::read_to_string(log).unwrap_or_default();
            let words: Vec<String> = text.lines().map(str::to_owned).collect();
            if words.len() >= count {
                return words;
            }
            assert!(Instant::now() < until, "{words:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let mut session = start(fake, &config("", &table));
    power.read_since(0);
    let cycle = |session: &mut Session| {
        for line in ["ac on", "ac off"] {
            power.say(line);
            let osd = appears(session);
            goes(session, &osd);
        }
    };
    cycle(&mut session);
    assert!(!log.exists(), "a command ran without the item");

    // With the item they look as at a start: the battery is low. Nothing is shown for that,
    // and UPower is not asked anew.
    let before = power.reads();
    session.save(&config("\"battery\"", &table));
    assert_eq!(words(&log, 1), ["low"]);
    nothing(&mut session);
    assert_eq!(power.reads(), before);
    cycle(&mut session);
    let mut all = words(&log, 3);
    all.sort();
    assert_eq!(all, ["low", "off", "on"]);

    // Without it they stop, and the display goes on.
    session.save(&config("", &table));
    nothing(&mut session);
    cycle(&mut session);
    assert_eq!(words(&log, 3).len(), 3);
    session.end();
    power.end();
}

#[test]
fn upower_is_asked_only_for_an_item_or_the_display() {
    let mut fake = Fake::new();
    let Some(power) = Power::start(&mut fake, &ON_BATTERY) else {
        return;
    };
    let server = server(&mut fake);
    let mut session = start(fake, &config("", "show = [\"volume\"]\n"));
    subscribed(&mut session, &server, 1);
    settled();
    assert_eq!(power.reads(), 0);
    let table = format!("show = [\"volume\", \"power\"]\n{STAYS}");
    session.save(&config("", &table));
    power.read_since(0);
    nothing(&mut session);
    // It replaces what the sound has brought.
    server.command("sink one vol=60");
    let osd = appears(&mut session);
    power.say("ac on");
    redrawn(&mut session, &osd);
    server.command("sink one vol=70");
    redrawn(&mut session, &osd);
    // Which what the battery says then does not take back.
    power.say_read("set BAT0 percentage=61");
    quiet(&mut session, Some(&osd));
    session.save(&config("", "show = [\"volume\"]\n"));
    goes(&mut session, &osd);
    let before = power.reads();
    power.say("ac off");
    nothing(&mut session);
    assert_eq!(power.reads(), before);
    session.end();
    power.end();
}

const RUN_COMMAND: u32 = 0;
const SUBSCRIBE: u32 = 2;
const GET_INPUTS: u32 = 100;
const EVENT_INPUT: u32 = 0x8000_0015;
const DONE: &str = r#"[ { "success": true } ]"#;
const NEXT: &str = "input type:keyboard xkb_switch_layout next";
const BOTH: [&str; 2] = ["EurKEY (US)", "German"];

fn keyboard(identifier: &str, names: &[&str], active: usize) -> String {
    let names: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    format!(
        r#"{{"type":"keyboard","identifier":"{identifier}","xkb_layout_names":[{}],"xkb_active_layout_index":{active}}}"#,
        names.join(",")
    )
}

/// A bar with a labwc IPC played by hand.
struct Switcher {
    s: Session,
    ipc: Ipc,
}

impl Switcher {
    fn start(config: &str) -> Self {
        let fake = Fake::new();
        let path = fake.file("ipc.sock");
        let listener = UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let popups = Popups {
            config,
            version: None,
        };
        let s = Session::start_all(false, false, Some(&path), fake, popups);
        let pid = s.bar.pid();
        let ipc = Ipc {
            listener,
            peer: None,
            pid,
        };
        Self { s, ipc }
    }

    /// Accepts the connection and answers up to the layouts.
    fn connect(&mut self, active: usize) {
        self.ipc.accept();
        assert_eq!(self.ipc.message(), (SUBSCRIBE, r#"["input"]"#.to_owned()));
        self.ipc.send(SUBSCRIBE, OK);
        assert_eq!(self.ipc.message().0, RUN_COMMAND);
        self.ipc.send(RUN_COMMAND, DONE);
        assert_eq!(self.ipc.message().0, GET_INPUTS);
        let inputs = format!("[{}]", keyboard("one", &BOTH, active));
        self.ipc.send(GET_INPUTS, &inputs);
    }

    fn event(&mut self, change: &str, identifier: &str, names: &[&str], active: usize) {
        let input = keyboard(identifier, names, active);
        let event = format!(r#"{{"change":"{change}","input":{input}}}"#);
        self.ipc.send(EVENT_INPUT, &event);
    }

    fn switched(&mut self, active: usize) {
        self.event("xkb_layout", "one", &BOTH, active);
    }

    /// No connection is made.
    fn left_alone(&mut self) {
        std::thread::sleep(Duration::from_millis(300));
        assert!(self.ipc.listener.accept().is_err(), "connected");
    }
}

#[test]
fn a_switch_from_elsewhere_is_shown_without_the_item() {
    let table = format!("show = [\"keyboard-layout\"]\n{STAYS}");
    let mut rig = Switcher::start(&config("", &table));
    rig.connect(0);
    // Not at the start.
    nothing(&mut rig.s);
    rig.switched(1);
    let osd = appears(&mut rig.s);
    // Several keyboards telling the same, one after the other.
    rig.switched(1);
    rig.switched(1);
    quiet(&mut rig.s, Some(&osd));
    rig.switched(0);
    redrawn(&mut rig.s, &osd);
    // Its own request is for the item only.
    assert_eq!(rig.ipc.sent(), []);
    rig.s.end();
}

#[test]
fn only_a_switch_shows_the_layout() {
    let table = "show = [\"keyboard-layout\"]\ntimeout = 300\n";
    let mut rig = Switcher::start(&config("", table));
    rig.connect(1);
    // A keyboard that arrives, and has labwc start over at the first layout.
    rig.event("xkb_layout", "two", &BOTH, 0);
    nothing(&mut rig.s);
    // labwc is configured anew: the same layouts or others.
    rig.event("xkb_keymap", "two", &BOTH, 1);
    nothing(&mut rig.s);
    rig.event("xkb_keymap", "two", &["German", "French"], 0);
    nothing(&mut rig.s);
    rig.event("xkb_keymap", "two", &["German"], 0);
    nothing(&mut rig.s);
    rig.event("xkb_keymap", "two", &BOTH, 0);
    nothing(&mut rig.s);
    // The connection is lost, and the next one finds another layout.
    rig.ipc.peer = None;
    rig.connect(1);
    nothing(&mut rig.s);
    // A file read again; the connection stays.
    rig.s.save(&config("", &format!("{table}margin = 10\n")));
    nothing(&mut rig.s);
    rig.left_alone();
    rig.switched(0);
    let osd = appears(&mut rig.s);
    goes(&mut rig.s, &osd);
    rig.s.end();
}

#[test]
fn a_layout_chosen_on_the_bar_is_not_shown() {
    let table = format!("show = [\"keyboard-layout\"]\n{STAYS}");
    let mut rig = Switcher::start(&config("\"keyboard-layout\"", &table));
    rig.connect(0);
    nothing(&mut rig.s);
    rig.s.over_y(5);
    rig.s.button(LEFT, true);
    rig.s.button(LEFT, false);
    rig.s.drain();
    assert_eq!(rig.ipc.message(), (RUN_COMMAND, NEXT.to_owned()));
    // As labwc does it: the reply, then the event, then whatever is asked next.
    rig.ipc.send(RUN_COMMAND, DONE);
    rig.switched(1);
    assert_eq!(rig.ipc.message().0, GET_INPUTS);
    let inputs = format!("[{}]", keyboard("one", &BOTH, 1));
    rig.ipc.send(GET_INPUTS, &inputs);
    nothing(&mut rig.s);
    // A key afterwards is shown.
    rig.switched(0);
    appears(&mut rig.s);
    rig.s.end();
}

#[test]
fn the_ipc_is_asked_only_for_an_item_or_the_display() {
    let mut rig = Switcher::start(&config("", "show = []\n"));
    rig.left_alone();
    let table = "show = [\"keyboard-layout\"]\n";
    rig.s.save(&config("", table));
    rig.connect(0);
    nothing(&mut rig.s);
    // With the item as well, over the same connection, and without it again.
    rig.s.save(&config("\"keyboard-layout\"", table));
    rig.s.drain();
    rig.left_alone();
    rig.s.save(&config("", table));
    rig.s.drain();
    rig.left_alone();
    rig.switched(1);
    let osd = appears(&mut rig.s);
    // Neither: the connection goes.
    rig.s.save(&config("", "show = []\n"));
    goes(&mut rig.s, &osd);
    let mut byte = [0; 1];
    assert_eq!(std::io::Read::read(rig.ipc.peer(), &mut byte).unwrap(), 0);
    rig.left_alone();
    rig.s.end();
}

#[test]
fn a_labwc_without_layouts_brings_nothing() {
    let table = "show = [\"keyboard-layout\"]\n";
    let mut rig = Switcher::start(&config("", table));
    rig.ipc.accept();
    assert_eq!(rig.ipc.message().0, SUBSCRIBE);
    rig.ipc.send(SUBSCRIBE, r#"{"success": false}"#);
    nothing(&mut rig.s);
    assert_eq!(rig.ipc.sent(), []);
    let said = rig.s.finish();
    assert!(
        said.contains("no keyboard layouts from this labwc"),
        "{said}"
    );
}

#[test]
fn power_and_layout_leave_nothing_that_wakes() {
    let mut fake = Fake::new();
    let Some(power) = Power::start(&mut fake, &ON_BATTERY) else {
        return;
    };
    let path = fake.file("ipc.sock");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let table = config(
        "",
        "show = [\"power\", \"keyboard-layout\"]\ntimeout = 200\n",
    );
    let popups = Popups {
        config: &table,
        version: None,
    };
    let s = Session::start_all(false, false, Some(&path), fake, popups);
    let pid = s.bar.pid();
    let ipc = Ipc {
        listener,
        peer: None,
        pid,
    };
    let mut rig = Switcher { s, ipc };
    rig.connect(0);
    power.read_since(0);
    let slept = |rig: &mut Switcher| {
        rig.s.drain();
        std::thread::sleep(Duration::from_millis(500));
        let processes = [rig.s.bar.0.id(), rig.s.bar.pid()];
        let before = processes.map(threads_and_sleeps);
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(processes.map(threads_and_sleeps), before);
        assert_eq!(before.map(|b| b.0), [1, 1], "threads");
    };
    slept(&mut rig);
    power.say("ac on");
    let osd = appears(&mut rig.s);
    goes(&mut rig.s, &osd);
    rig.switched(1);
    let osd = appears(&mut rig.s);
    goes(&mut rig.s, &osd);
    slept(&mut rig);
    rig.s.end();
    power.end();
}
