//! The on-screen display of a running bar, against a made-up compositor, sound server and
//! backlight. The machine's are never touched.

#[path = "common/backlight.rs"]
mod backlight;
#[path = "common/bus.rs"]
mod bus;
mod common;
#[path = "common/pulse.rs"]
mod pulse;

use std::cell::RefCell;
use std::time::{Duration, Instant};

use backlight::{Sys, logind};
use bus::Bus;
use common::session::{MIDDLE, Popups, REGISTRY, Request, Session};
use common::{Fake, event, threads_and_sleeps};
use pulse::Server;
use specbar::volume::protocol;
use zbus::connection;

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
fn it_appears_for_changes_from_elsewhere_without_any_item() {
    let mut fake = Fake::new();
    let server = server(&mut fake);
    let osd_table = format!("show = [\"volume\", \"microphone\"]\n{STAYS}");
    let mut session = start(fake, &config("", &osd_table));
    // Neither at the start nor for the same again.
    subscribed(&mut session, &server, 1);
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
