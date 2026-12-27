//! The calendar: the popup asked of a compositor played by hand, the keys and the pointer on it,
//! and the clipboard. Which days it shows is found out as a user would: by clicking one and
//! pasting it.

mod common;

use std::io::{Read, Write};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::time::{Duration, Instant};

use common::session::{HEIGHT, LEFT, MIDDLE, Popups, REGISTRY, RIGHT, Request, SERVER, Session};
use common::{Fake, event};
use jiff::civil::{Date, Weekday};
use jiff::tz::TimeZone;
use specbar::calendar::view::{self, Geometry, Hit, Page};
use specbar::calendar::{self, Month, Months};
use specbar::config::Config;
use specbar::locale::Names;
use specbar::text::Text;

/// Of the compositor's requests and events.
const DESTROY: u16 = 0;
const COMMIT: u16 = 6;
const ATTACH: u16 = 1;
/// `zwlr_layer_surface_v1.set_keyboard_interactivity` and its values for none and exclusive.
const SET_KEYBOARD: u16 = 4;
const NONE: u32 = 0;
const EXCLUSIVE: u32 = 1;
/// `wl_seat.capabilities` of a pointer and a keyboard.
const POINTER_AND_KEYBOARD: u32 = 3;
const ESC: u32 = 1;
const HOME: u32 = 102;
const UP: u32 = 103;
const PAGEUP: u32 = 104;
const LEFTWARDS: u32 = 105;
const RIGHTWARDS: u32 = 106;
const DOWN: u32 = 108;
/// The height of the pointer over the clock, which is all the bar shows.
const CLOCK: u32 = 10;

/// Without anything that would make the sizes hard to tell.
const CALENDAR: &str = "[calendar]\nbackground = \"none\"\npadding = [0, 0]\ngrid = false\n\
    week_numbers = \"off\"\nweekdays = \"none\"\nfirst_weekday = \"monday\"\n\
    date_format = \"%Y-%m-%d\"\n";

/// A calendar as the bar asked for it.
struct Calendar {
    surface: u32,
    popup: u32,
    width: u32,
    height: u32,
}

impl Calendar {
    /// The middle of the day at `n` of the 42, counted row by row.
    fn day(&self, n: usize) -> (u32, u32) {
        // Header, gap and six rows of one font: see `calendar::view`.
        assert_eq!((self.height - 36) % 7, 0, "{}", self.height);
        let font = (self.height - 36) / 7;
        let (column, row) = (n as u32 % 7, n as u32 / 7);
        let x = self.width / 7 * column + self.width / 14;
        (x, font + 12 + row * (font + 4) + font / 2)
    }

    fn previous(&self) -> (u32, u32) {
        (self.width / 14, 10)
    }

    fn next(&self) -> (u32, u32) {
        (self.width - self.width / 14, 10)
    }

    fn title(&self) -> (u32, u32) {
        (self.width / 2, 10)
    }
}

struct Test {
    session: Session,
    manager: u32,
    keyboard: u32,
}

impl Test {
    fn start(config: &str, fake: Fake) -> Self {
        let config = format!("[panel]\nitems = [\"clock\"]\n{config}");
        let popups = Popups {
            config: &config,
            version: Some(6),
        };
        let mut session = Session::start_all(false, false, None, fake, popups);
        let seat = session.seat;
        event(&mut session.peer, seat, 0, &[POINTER_AND_KEYBOARD]);
        common::global(&mut session.peer, REGISTRY, 50, "wl_data_device_manager", 3);
        let seen = session.drain();
        let manager = seen
            .iter()
            .find(|r| (r.0, r.1) == (REGISTRY, 0) && r.2[0] == 50)
            .map(|r| r.2[r.2.len() - 1])
            .expect("the data device manager is not bound");
        let keyboard = session.keyboard;
        assert_ne!(keyboard, 0);
        Self {
            session,
            manager,
            keyboard,
        }
    }

    /// A bar with the calendar in UTC, and the lines of `more`.
    fn utc(more: &str) -> Self {
        let config = format!("{CALENDAR}timezone = \"UTC\"\n{more}");
        Self::start(&config, Fake::new())
    }

    fn click_at_clock(&mut self) -> Vec<Request> {
        self.click_clock_with(LEFT)
    }

    fn click_clock_with(&mut self, button: u32) -> Vec<Request> {
        self.session.over_y(CLOCK);
        // The tooltip comes up before the click, as it can on a busy machine.
        let mut requests = self.session.drain();
        self.session.button(button, true);
        self.session.button(button, false);
        requests.extend(self.session.drain());
        requests
    }

    /// The calendar that `requests` ask for, if any.
    fn asked_for(&self, requests: &[Request]) -> Option<(u32, Calendar)> {
        let find = |object: u32, opcode: u16| {
            requests
                .iter()
                .find(|r| (r.0, r.1) == (object, opcode))
                .map(|r| r.2.clone())
        };
        let session = &self.session;
        // A tooltip is a popup too: the calendar is the one that grabs.
        let (xdg, get) = requests
            .iter()
            .filter(|r| (r.0, r.1) == (session.wm_base, 2))
            .filter_map(|r| Some((r.2.clone(), find(r.2[0], 2)?)))
            .find(|(_, get)| find(get[0], 1).is_some())?;
        let positioner = get[2];
        let size = find(positioner, 1)?;
        let parented = |r: &Request| (r.0, r.1) == (session.layer_surface, 5) && r.2 == [get[0]];
        assert!(requests.iter().any(parented));
        // Top right of the clock, sliding both ways to stay on the output.
        assert_eq!(find(positioner, 3)?, [7]);
        assert_eq!(find(positioner, 4)?, [8]);
        assert_eq!(find(positioner, 5)?, [3]);
        // A grab, with the serial of the click.
        assert_eq!(find(get[0], 1)?, [session.seat, 2]);
        let calendar = Calendar {
            surface: xdg[1],
            popup: get[0],
            width: size[0],
            height: size[1],
        };
        Some((xdg[0], calendar))
    }

    /// Clicks the clock, and places and draws the calendar.
    fn open(&mut self) -> Calendar {
        self.open_with(LEFT)
    }

    fn open_with(&mut self, button: u32) -> Calendar {
        let requests = self.click_clock_with(button);
        self.place(&requests)
    }

    /// Places and draws the calendar that `requests` ask for.
    fn place(&mut self, requests: &[Request]) -> Calendar {
        let (xdg, calendar) = self.asked_for(requests).expect("no calendar");
        self.session.popup_surfaces.push(calendar.surface);
        let size = [0, 0, calendar.width, calendar.height];
        event(&mut self.session.peer, calendar.popup, 0, &size);
        event(&mut self.session.peer, xdg, 0, &[7]);
        let drawn = self.session.drain();
        assert!(commits(&drawn, &calendar) > 0, "not drawn");
        calendar
    }

    /// Moves onto `at` of the calendar, and clicks.
    fn click(&mut self, calendar: &Calendar, at: (u32, u32)) -> Vec<Request> {
        self.over(calendar, at);
        self.session.button(LEFT, true);
        self.session.button(LEFT, false);
        self.session.drain()
    }

    fn over(&mut self, calendar: &Calendar, (x, y): (u32, u32)) {
        let surface = calendar.surface;
        self.session.pointer(0, &[1, surface, x << 8, y << 8]);
        self.session.frame();
    }

    fn key(&mut self, key: u32) -> Vec<Request> {
        let keyboard = self.keyboard;
        for state in [1, 0] {
            event(&mut self.session.peer, keyboard, 3, &[9, 0, key, state]);
        }
        self.session.drain()
    }

    fn wheel(&mut self, calendar: &Calendar, notches: i32) -> Vec<Request> {
        self.over(calendar, calendar.title());
        self.session.pointer(9, &[0, (120 * notches) as u32]);
        self.session
            .pointer(4, &[0, 0, (15 * notches * 256) as u32]);
        self.session.frame();
        self.session.drain()
    }

    /// Clicks the day at `n` and returns the source of the clipboard.
    fn copy(&mut self, calendar: &Calendar, n: usize) -> u32 {
        self.copy_at(calendar, calendar.day(n))
    }

    fn copy_at(&mut self, calendar: &Calendar, at: (u32, u32)) -> u32 {
        let requests = self.click(calendar, at);
        let source = requests
            .iter()
            .find(|r| (r.0, r.1) == (self.manager, 0))
            .expect("no data source")
            .2[0];
        let offered = requests.iter().filter(|r| (r.0, r.1) == (source, 0));
        assert_eq!(offered.count(), 5);
        // Set as the selection, with the serial of the click.
        assert!(
            requests
                .iter()
                .any(|r| r.1 == 1 && r.2 == [source, 2] && r.0 != source),
            "{requests:?}"
        );
        source
    }

    /// Asks `source` to write to `pipe`, as a paste does.
    fn send(&mut self, source: u32, pipe: OwnedFd) {
        send_with_fd(&self.session, source, "text/plain", pipe.as_fd());
    }

    /// What the day at `n` puts on the clipboard.
    fn paste(&mut self, calendar: &Calendar, n: usize) -> String {
        self.paste_at(calendar, calendar.day(n))
    }

    /// What a click at `at` puts on the clipboard.
    fn paste_at(&mut self, calendar: &Calendar, at: (u32, u32)) -> String {
        let source = self.copy_at(calendar, at);
        let (mut read, write) = std::io::pipe().unwrap();
        self.send(source, write.into());
        self.session.drain();
        let mut text = String::new();
        read.read_to_string(&mut text).unwrap();
        text
    }

    /// The first day shown, by pasting it.
    fn first(&mut self, calendar: &Calendar) -> String {
        self.paste(calendar, 0)
    }

    fn end(self) {
        self.session.end();
    }
}

/// `wl_data_source.send`, whose descriptor travels beside the message.
fn send_with_fd(session: &Session, source: u32, mime: &str, fd: BorrowedFd<'_>) {
    let mut bytes = mime.as_bytes().to_vec();
    bytes.push(0);
    let mut words = Vec::new();
    common::session::string(&mut words, &bytes);
    let size = 8 + 4 * words.len() as u32;
    let message: Vec<u8> = [source, size << 16 | 1]
        .iter()
        .chain(&words)
        .flat_map(|w| w.to_ne_bytes())
        .collect();
    let fds = [fd];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = rustix::net::SendAncillaryBuffer::new(&mut space);
    assert!(control.push(rustix::net::SendAncillaryMessage::ScmRights(&fds)));
    let sent = rustix::net::sendmsg(
        &session.peer,
        &[std::io::IoSlice::new(&message)],
        &mut control,
        rustix::net::SendFlags::empty(),
    )
    .unwrap();
    assert_eq!(sent, message.len());
}

fn commits(requests: &[Request], calendar: &Calendar) -> usize {
    let surface = calendar.surface;
    requests
        .iter()
        .filter(|r| (r.0, r.1) == (surface, COMMIT))
        .count()
}

fn closed(requests: &[Request], calendar: &Calendar) -> bool {
    let popup = calendar.popup;
    requests.iter().any(|r| (r.0, r.1) == (popup, DESTROY))
}

fn today() -> Date {
    calendar::today(jiff::Timestamp::now(), &TimeZone::UTC)
}

/// The first day of the page of the month `by` months from today's.
fn first_of(by: i32) -> String {
    let month = Month::of(today()).plus(by);
    calendar::grid(month, Weekday::Monday)[0]
        .unwrap()
        .to_string()
}

#[test]
fn every_way_of_closing() {
    let mut test = Test::utc("");
    // Escape; a second one does nothing.
    let calendar = test.open();
    assert!(closed(&test.key(ESC), &calendar), "escape");
    assert!(test.key(ESC).iter().all(|r| r.0 != calendar.popup));
    // The compositor, for a click elsewhere.
    let calendar = test.open();
    event(&mut test.session.peer, calendar.popup, 1, &[]);
    assert!(closed(&test.session.drain(), &calendar), "popup_done");
    // The clock again: it closes, and the release does not open another.
    let calendar = test.open();
    let surface = calendar.surface;
    test.session.pointer(1, &[1, surface]);
    let requests = test.click_at_clock();
    assert!(closed(&requests, &calendar), "a click on the clock");
    assert!(test.asked_for(&requests).is_none(), "opened again");
    // And then opens again.
    let calendar = test.open();
    // Another button on the bar closes it too.
    test.session.pointer(1, &[1, calendar.surface]);
    test.session.over_y(CLOCK);
    test.session.button(RIGHT, true);
    test.session.button(RIGHT, false);
    assert!(closed(&test.session.drain(), &calendar), "a right click");
    test.end();
}

/// What `requests` ask the bar's surface to be for the keyboard, in order.
fn keyboard(test: &Test, requests: &[Request]) -> Vec<u32> {
    let layer = test.session.layer_surface;
    let asked = requests
        .iter()
        .filter(|r| (r.0, r.1) == (layer, SET_KEYBOARD));
    asked.map(|r| r.2[0]).collect()
}

fn position(requests: &[Request], object: u32, opcode: u16) -> usize {
    let found = requests.iter().position(|r| (r.0, r.1) == (object, opcode));
    found.unwrap_or_else(|| panic!("no {object}.{opcode} in {requests:?}"))
}

/// A way of closing the calendar, which returns what it led to.
type Close = fn(&mut Test, &Calendar) -> Vec<Request>;

/// The keyboard is asked for before the grab, with a sync between, and given back however the
/// calendar closes. A tooltip never asks.
#[test]
fn the_bar_has_the_keyboard_only_while_it_is_open() {
    let mut test = Test::utc("");
    test.session.over_y(CLOCK);
    let tooltip = test.session.drain();
    assert!(
        tooltip
            .iter()
            .any(|r| (r.0, r.1) == (test.session.wm_base, 2)),
        "no tooltip"
    );
    assert_eq!(keyboard(&test, &tooltip), [0u32; 0], "a tooltip");

    let close: [(&str, Close); 4] = [
        ("escape", |test, _| test.key(ESC)),
        ("popup_done", |test, calendar| {
            event(&mut test.session.peer, calendar.popup, 1, &[]);
            test.session.drain()
        }),
        ("a click on the bar", |test, calendar| {
            test.session.pointer(1, &[1, calendar.surface]);
            test.click_at_clock()
        }),
        ("a reload", |test, _| {
            let config = format!("[panel]\nitems = [\"clock\"]\n{CALENDAR}grid = true\n");
            test.session.save(&config.replace("grid = false\n", ""));
            std::thread::sleep(Duration::from_millis(300));
            test.session.drain()
        }),
    ];
    for (how, close) in close {
        test.session.pointer(1, &[1, test.session.surface]);
        let requests = test.click_at_clock();
        let (xdg, calendar) = test.asked_for(&requests).expect("no calendar");
        assert_eq!(keyboard(&test, &requests), [EXCLUSIVE], "{how}");
        let surface = test.session.surface;
        let asked = position(&requests, test.session.layer_surface, SET_KEYBOARD);
        let committed = asked + position(&requests[asked..], surface, COMMIT);
        let synced = committed + position(&requests[committed..], 1, 0);
        assert!(
            synced < position(&requests, calendar.popup, 1),
            "{how}: the grab"
        );
        event(&mut test.session.peer, xdg, 0, &[7]);
        test.session.popup_surfaces.push(calendar.surface);
        let drawn = test.session.drain();
        assert_eq!(keyboard(&test, &drawn), [0u32; 0], "{how}");

        let requests = close(&mut test, &calendar);
        assert!(closed(&requests, &calendar), "{how}");
        assert_eq!(keyboard(&test, &requests), [NONE], "{how}");
        // The popup goes first, and the change is committed.
        let given = position(&requests, test.session.layer_surface, SET_KEYBOARD);
        assert!(
            position(&requests, calendar.popup, DESTROY) < given,
            "{how}"
        );
        position(&requests[given..], surface, COMMIT);
    }
    test.end();
}

/// niri leaves the keyboard where it is once a grab is taken, so the grab has to wait.
#[test]
fn the_grab_waits_for_the_compositor_to_have_seen_the_request() {
    let mut test = Test::utc("");
    test.session.held_syncs = Some(Vec::new());
    let requests = test.click_at_clock();
    let held = test.session.held_syncs.take().unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(keyboard(&test, &requests), [EXCLUSIVE]);
    assert!(
        test.asked_for(&requests).is_none(),
        "grabbed before the sync"
    );
    event(&mut test.session.peer, held[0], 0, &[0]);
    let after = test.session.drain();
    // `xdg_popup.grab`, and then the commit that asks for a configure.
    let grab = after
        .iter()
        .position(|r| r.1 == 1 && r.2 == [test.session.seat, 2])
        .expect("no grab");
    assert!(
        after[grab..]
            .iter()
            .any(|r| r.1 == COMMIT && r.0 != test.session.surface)
    );
    test.end();
}

/// Before version 4 the request is a boolean: the same value says yes.
#[test]
fn an_old_layer_shell_is_asked_the_same() {
    for version in [1, 3] {
        let mut fake = Fake::new();
        fake.layer_version = version;
        let mut test = Test::start(&format!("{CALENDAR}timezone = \"UTC\"\n"), fake);
        let requests = test.click_at_clock();
        assert_eq!(keyboard(&test, &requests), [EXCLUSIVE], "version {version}");
        let (_, calendar) = test.asked_for(&requests).expect("no calendar");
        event(&mut test.session.peer, calendar.popup, 1, &[]);
        let requests = test.session.drain();
        assert_eq!(keyboard(&test, &requests), [NONE]);
        test.end();
    }
}

#[test]
fn no_tooltip_while_it_is_open() {
    let mut test = Test::utc("");
    let calendar = test.open();
    test.session.pointer(1, &[1, calendar.surface]);
    test.session.over_y(CLOCK);
    let requests = test.session.drain();
    let wm_base = test.session.wm_base;
    assert!(requests.iter().all(|r| (r.0, r.1) != (wm_base, 2)));
    // Afterwards the pointer, resting on the clock, gets it.
    let requests = test.key(ESC);
    assert!(requests.iter().any(|r| (r.0, r.1) == (wm_base, 2)));
    test.end();
}

#[test]
fn the_months_turn_by_arrows_keys_and_wheel() {
    let mut test = Test::utc("");
    let calendar = test.open();
    assert_eq!(test.first(&calendar), first_of(0));
    test.click(&calendar, calendar.next());
    assert_eq!(test.first(&calendar), first_of(1));
    test.click(&calendar, calendar.previous());
    test.click(&calendar, calendar.previous());
    assert_eq!(test.first(&calendar), first_of(-1));
    test.click(&calendar, calendar.title());
    assert_eq!(test.first(&calendar), first_of(0));
    test.wheel(&calendar, 2);
    assert_eq!(test.first(&calendar), first_of(2));
    test.wheel(&calendar, -3);
    assert_eq!(test.first(&calendar), first_of(-1));
    for (key, by) in [
        (HOME, 0),
        (RIGHTWARDS, 1),
        (LEFTWARDS, 0),
        (PAGEUP, -1),
        (DOWN, 11),
        (UP, -1),
        (UP, -13),
        (HOME, 0),
    ] {
        test.key(key);
        assert_eq!(test.first(&calendar), first_of(by), "key {key}");
    }
    // Flipping does not change the size, and a day of another month keeps the month.
    let requests = test.key(RIGHTWARDS);
    assert!(requests.iter().all(|r| (r.0, r.1) != (calendar.popup, 2)));
    test.paste(&calendar, 41);
    assert_eq!(test.first(&calendar), first_of(1));
    test.end();
}

#[test]
fn a_day_is_copied_and_the_title_says_so_for_a_moment() {
    let mut test = Test::utc("");
    let calendar = test.open();
    let month = calendar::grid(Month::of(today()), Weekday::Monday);
    for n in [0, 10, 41] {
        assert_eq!(test.paste(&calendar, n), month[n].unwrap().to_string());
    }
    // After a while the title is the month again, and nothing else wakes the bar.
    std::thread::sleep(Duration::from_millis(1700));
    assert!(commits(&test.session.drain(), &calendar) > 0);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(commits(&test.session.drain(), &calendar), 0);
    test.end();
}

#[test]
fn the_clipboard_outlives_the_calendar_until_another_takes_it() {
    let mut test = Test::utc("");
    let calendar = test.open();
    let first = test.copy(&calendar, 0);
    // A second copy replaces the first source.
    let requests = test.click(&calendar, calendar.day(1));
    assert!(requests.contains(&(first, 1, Vec::new())), "not destroyed");
    let second = test.copy(&calendar, 2);
    test.key(ESC);
    let (mut read, write) = std::io::pipe().unwrap();
    test.send(second, write.into());
    test.session.drain();
    let mut text = String::new();
    read.read_to_string(&mut text).unwrap();
    assert_eq!(text.len(), 10);
    // Cancelled: the source is destroyed.
    event(&mut test.session.peer, second, 2, &[]);
    assert!(test.session.drain().contains(&(second, 1, Vec::new())));
    test.end();
}

/// Fills the pipe to the last byte and returns what it holds.
fn fill(write: &mut std::io::PipeWriter) -> usize {
    use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
    let flags = fcntl_getfl(&*write).unwrap();
    fcntl_setfl(&*write, flags | OFlags::NONBLOCK).unwrap();
    let mut size = 0;
    for chunk in [4096, 1] {
        while let Ok(n) = write.write(&vec![b'x'; chunk]) {
            size += n;
        }
    }
    fcntl_setfl(&*write, flags).unwrap();
    size
}

#[test]
fn a_receiver_that_hangs_or_has_gone_does_not_stall_the_bar() {
    let mut test = Test::utc("");
    let calendar = test.open();
    let source = test.copy(&calendar, 0);
    // Gone before anything is written.
    let (read, write) = std::io::pipe().unwrap();
    drop(read);
    test.send(source, write.into());
    test.session.drain();
    // A full pipe that nobody reads: nothing of the text can be written.
    let (mut read, mut write) = std::io::pipe().unwrap();
    let size = fill(&mut write);
    test.send(source, write.into());
    // The bar goes on answering meanwhile.
    test.key(RIGHTWARDS);
    assert_eq!(test.first(&calendar), first_of(1));
    // And gives it up in the end: the pipe is closed.
    let start = Instant::now();
    std::thread::sleep(Duration::from_secs(6));
    test.session.drain();
    let mut got = Vec::new();
    read.read_to_end(&mut got).unwrap();
    assert_eq!(got.len(), size);
    assert!(start.elapsed() < Duration::from_secs(20));
    test.end();
}

#[test]
fn what_others_copy_is_not_kept() {
    let mut test = Test::utc("");
    let calendar = test.open();
    let requests = test.click(&calendar, calendar.day(0));
    let device = requests
        .iter()
        .find(|r| (r.0, r.1) == (test.manager, 1))
        .expect("no data device")
        .2[0];
    // The first object that the compositor creates.
    let offer = SERVER;
    event(&mut test.session.peer, device, 0, &[offer]);
    event(&mut test.session.peer, device, 5, &[offer]);
    assert!(test.session.drain().contains(&(offer, 2, Vec::new())));
    // And an empty clipboard.
    event(&mut test.session.peer, device, 5, &[0]);
    test.session.drain();
    test.end();
}

#[test]
fn the_bar_may_go_while_it_is_open() {
    for output_removed in [true, false] {
        let mut test = Test::utc("");
        let calendar = test.open();
        if output_removed {
            let name = test.session.output_name;
            event(&mut test.session.peer, REGISTRY, 1, &[name]);
        } else {
            // The layer surface is closed.
            let layer = test.session.layer_surface;
            event(&mut test.session.peer, layer, 1, &[]);
        }
        let requests = test.session.drain();
        let at = |object| {
            requests
                .iter()
                .position(|r| (r.0, r.1) == (object, DESTROY))
        };
        // The popup first.
        assert!(closed(&requests, &calendar), "{output_removed}");
        assert!(at(calendar.popup) < at(calendar.surface));
        test.end();
    }
}

/// A TZif file of a zone with a constant offset in seconds.
fn tzif(offset: i32) -> Vec<u8> {
    let mut data = Vec::new();
    for _ in 0..2 {
        data.extend_from_slice(b"TZif2");
        data.extend_from_slice(&[0; 15]);
        for count in [0u32, 0, 0, 0, 1, 4] {
            data.extend_from_slice(&count.to_be_bytes());
        }
        data.extend_from_slice(&offset.to_be_bytes());
        data.extend_from_slice(&[0, 0]);
        data.extend_from_slice(b"TST\0");
    }
    data.extend_from_slice(b"\n\n");
    data
}

/// A bar whose system zone is a file with this offset, and whose clock ticks each second.
fn system_zone(offset: i32) -> (Test, std::path::PathBuf) {
    let mut fake = Fake::new();
    let zone = fake.file("localtime");
    std::fs::write(&zone, tzif(offset)).unwrap();
    fake.set_env("SPECBAR_ZONE_FILE", zone.to_str().unwrap());
    let config = format!(
        "{CALENDAR}[clock]\nlines = [{{ format = \"%S\", font = \"Sans 8\" }}]\n\
         tooltip = \"\"\n"
    );
    (Test::start(&config, fake), zone)
}

#[test]
fn midnight_passes_while_it_is_open() {
    midnight_passes(LEFT);
}

#[test]
fn midnight_passes_while_three_months_are_open() {
    midnight_passes(MIDDLE);
}

#[test]
fn midnight_passes_while_a_year_is_open() {
    midnight_passes(RIGHT);
}

fn midnight_passes(button: u32) {
    // The offset that makes it some seconds before midnight now.
    let now = jiff::Timestamp::now().as_second();
    let wait: i64 = 6;
    let mut offset = (86_400 - wait - now.rem_euclid(86_400)) as i32;
    if offset < -43_200 {
        offset += 86_400;
    } else if offset > 43_200 {
        offset -= 86_400;
    }
    let midnight = now + wait;
    let (mut test, _) = system_zone(offset);
    let calendar = test.open_with(button);
    // Nothing is drawn again while the day stays, although the clock ticks.
    std::thread::sleep(Duration::from_millis(1200));
    let requests = test.session.drain();
    if jiff::Timestamp::now().as_second() < midnight {
        assert_eq!(commits(&requests, &calendar), 0, "before midnight");
    }
    while jiff::Timestamp::now().as_second() <= midnight {
        std::thread::sleep(Duration::from_millis(200));
    }
    let requests = test.session.drain();
    assert!(commits(&requests, &calendar) > 0, "after midnight");
    let surface = calendar.surface;
    assert!(requests.iter().any(|r| (r.0, r.1) == (surface, ATTACH)));
    test.end();
}

#[test]
fn a_new_system_zone_moves_today() {
    // Twenty-six hours apart, so always on another date.
    let (mut test, zone) = system_zone(14 * 3600);
    let calendar = test.open();
    std::fs::write(&zone, tzif(-12 * 3600)).unwrap();
    assert!(commits(&test.session.drain(), &calendar) > 0);
    test.end();
}

#[test]
fn further_clocks_tick_only_while_it_is_open() {
    let mut test =
        Test::utc("[[calendar.clocks]]\nlabel = \"UTC\"\ntimezone = \"UTC\"\nformat = \"%T\"\n");
    let calendar = test.open();
    std::thread::sleep(Duration::from_millis(1200));
    assert!(commits(&test.session.drain(), &calendar) > 0);
    let surface = test.session.surface;
    test.key(ESC);
    // The clock of the bar shows minutes: at most one tick of its own.
    std::thread::sleep(Duration::from_millis(2200));
    let requests = test.session.drain();
    let ticks = requests.iter().filter(|r| (r.0, r.1) == (surface, COMMIT));
    assert!(ticks.count() <= 1);
    test.end();
}

#[test]
fn a_command_runs_in_its_place() {
    let fake = Fake::new();
    let ran = fake.file("ran");
    let config = format!("[clock]\ncommand = \"touch {}\"\n", ran.display());
    let mut test = Test::start(&config, fake);
    let requests = test.click_at_clock();
    assert!(test.asked_for(&requests).is_none());
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ran.exists() {
        assert!(Instant::now() < deadline, "not run");
        std::thread::sleep(Duration::from_millis(10));
    }
    test.end();
}

/// The calendar of the views of several months, worked out as the bar does: with names that do
/// not follow the machine's language.
struct Expected {
    config: Config,
    names: Names,
    at: Geometry,
}

const ENGLISH: &str = "locale = \"en_US\"\ntimezone = \"UTC\"\n";

impl Expected {
    /// Beside the bar of the fake session, on an output of this size.
    fn new(months: Months, output: (i32, i32)) -> Self {
        let config = Config::parse(&format!("{CALENDAR}{ENGLISH}")).unwrap();
        let names = Names::find("en_US").unwrap();
        let room = (output.0 - 42, HEIGHT as i32);
        let at = view::fit(
            &config.calendar,
            &names,
            &[],
            120,
            &mut Text::default(),
            months,
            room,
        );
        Self { config, names, at }
    }

    fn size(&self) -> (u32, u32) {
        (self.at.size.0 as u32, self.at.size.1 as u32)
    }

    /// Where `hit` is while `month` is the one turned to.
    fn find(&self, month: Month, hit: Hit) -> (u32, u32) {
        let page = Page {
            month,
            today: today(),
            hover: None,
            copied: None,
            clocks: &[],
        };
        let shown = view::view(&self.config.calendar, &self.names, &self.at, &page);
        let (rect, _) = shown.hits.iter().find(|h| h.1 == hit).expect("not shown");
        (
            (rect.x + rect.width / 2) as u32,
            (rect.y + rect.height / 2) as u32,
        )
    }

    /// Clicks the day `date` of the calendar, which is shown while `month` is turned to, and
    /// checks that this is the date copied.
    fn check(&self, test: &mut Test, calendar: &Calendar, month: Month, date: Date) {
        let at = self.find(month, Hit::Day(date));
        assert_eq!(test.paste_at(calendar, at), date.to_string(), "{month:?}");
    }
}

/// The 15th of the month.
fn mid(month: Month) -> Date {
    jiff::civil::date(month.year, month.month, 15)
}

/// The size of the output that the fake session does not tell.
const UNTOLD: (i32, i32) = (1024, 600);

fn size(calendar: &Calendar) -> (u32, u32) {
    (calendar.width, calendar.height)
}

fn views() -> Test {
    Test::start(&format!("{CALENDAR}{ENGLISH}"), Fake::new())
}

#[test]
fn three_buttons_open_one_three_and_twelve_months() {
    let mut test = views();
    let mut sizes = Vec::new();
    for (button, months) in [
        (LEFT, Months::One),
        (MIDDLE, Months::Three),
        (RIGHT, Months::Twelve),
    ] {
        let calendar = test.open_with(button);
        let expected = Expected::new(months, UNTOLD);
        assert_eq!(expected.at.months, months);
        assert_eq!(size(&calendar), expected.size(), "{months:?}");
        sizes.push(size(&calendar));
        // Today is there to be copied.
        let month = Month::of(today());
        expected.check(&mut test, &calendar, month, today());
        test.key(ESC);
    }
    sizes.dedup();
    assert_eq!(sizes.len(), 3, "{sizes:?}");
    test.end();
}

#[test]
fn another_button_changes_the_view_and_the_same_one_closes() {
    let mut test = views();
    let mut calendar = test.open();
    for (button, months) in [
        (MIDDLE, Months::Three),
        (RIGHT, Months::Twelve),
        (LEFT, Months::One),
        (RIGHT, Months::Twelve),
    ] {
        test.session.pointer(1, &[1, calendar.surface]);
        let requests = test.click_clock_with(button);
        assert!(closed(&requests, &calendar), "{months:?}");
        // The bar keeps the keyboard for the new one.
        assert!(!keyboard(&test, &requests).contains(&NONE));
        calendar = test.place(&requests);
        assert_eq!(size(&calendar), Expected::new(months, UNTOLD).size());
    }
    test.session.pointer(1, &[1, calendar.surface]);
    let requests = test.click_clock_with(RIGHT);
    assert!(closed(&requests, &calendar));
    assert!(test.asked_for(&requests).is_none(), "opened again");
    test.end();
}

#[test]
fn a_button_with_a_command_or_none_only_closes() {
    let fake = Fake::new();
    let ran = fake.file("ran");
    let config = format!(
        "{CALENDAR}{ENGLISH}[clock]\nmiddle_command = \"touch {}\"\nright_command = \"\"\n",
        ran.display()
    );
    let mut test = Test::start(&config, fake);
    for button in [MIDDLE, RIGHT] {
        let calendar = test.open();
        test.session.pointer(1, &[1, calendar.surface]);
        let requests = test.click_clock_with(button);
        assert!(closed(&requests, &calendar), "{button:#x}");
        assert!(test.asked_for(&requests).is_none());
    }
    assert!(!ran.exists(), "the press that closed ran the command");
    // Without a calendar open each button does what it says.
    let requests = test.click_clock_with(RIGHT);
    assert!(test.asked_for(&requests).is_none());
    test.click_clock_with(MIDDLE);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ran.exists() {
        assert!(Instant::now() < deadline, "not run");
        std::thread::sleep(Duration::from_millis(10));
    }
    test.end();
}

#[test]
fn three_months_move_by_one() {
    let mut test = views();
    let expected = Expected::new(Months::Three, UNTOLD);
    let calendar = test.open_with(MIDDLE);
    let now = Month::of(today());
    // The first and the last month tell where it is.
    let check = |test: &mut Test, by: i32| {
        let month = now.plus(by);
        for day in [mid(month.plus(-1)), mid(month.plus(1))] {
            expected.check(test, &calendar, month, day);
        }
    };
    check(&mut test, 0);
    test.click(&calendar, expected.find(now, Hit::Next));
    check(&mut test, 1);
    let back = expected.find(now.plus(1), Hit::Previous);
    test.click(&calendar, back);
    test.click(&calendar, back);
    check(&mut test, -1);
    test.click(&calendar, expected.find(now.plus(-1), Hit::Title));
    check(&mut test, 0);
    test.wheel(&calendar, 2);
    check(&mut test, 2);
    for (key, by) in [
        (HOME, 0),
        (RIGHTWARDS, 1),
        (PAGEUP, 0),
        (LEFTWARDS, -1),
        (DOWN, 11),
        (UP, -1),
        (HOME, 0),
    ] {
        test.key(key);
        check(&mut test, by);
    }
    test.end();
}

#[test]
fn a_year_moves_by_a_year() {
    let mut test = views();
    let expected = Expected::new(Months::Twelve, UNTOLD);
    let calendar = test.open_with(RIGHT);
    let now = Month::of(today());
    let check = |test: &mut Test, by: i16| {
        let year = now.year + by;
        for (month, day) in [(1, 1), (12, 31)] {
            let date = jiff::civil::date(year, month, day);
            expected.check(test, &calendar, Month { year, month }, date);
        }
    };
    check(&mut test, 0);
    test.click(&calendar, expected.find(now, Hit::Next));
    check(&mut test, 1);
    test.click(&calendar, expected.find(now, Hit::Previous));
    test.click(&calendar, expected.find(now, Hit::Previous));
    check(&mut test, -1);
    test.click(&calendar, expected.find(now, Hit::Title));
    check(&mut test, 0);
    test.wheel(&calendar, -2);
    check(&mut test, -2);
    for (key, by) in [
        (HOME, 0),
        (RIGHTWARDS, 1),
        (DOWN, 2),
        (PAGEUP, 1),
        (LEFTWARDS, 0),
        (UP, -1),
        (HOME, 0),
    ] {
        test.key(key);
        check(&mut test, by);
    }
    // Copying leaves the size and the year as they are.
    let requests = test.key(RIGHTWARDS);
    assert!(requests.iter().all(|r| (r.0, r.1) != (calendar.popup, 2)));
    check(&mut test, 1);
    test.end();
}

#[test]
fn the_views_fit_the_output() {
    for output in [(1920, 1080), (500, 700)] {
        let mut test = views();
        let wl_output = test.session.output;
        let words = [1, output.0 as u32, output.1 as u32, 60_000];
        event(&mut test.session.peer, wl_output, 1, &words);
        event(&mut test.session.peer, wl_output, 2, &[]);
        test.session.drain();
        for (button, months) in [(MIDDLE, Months::Three), (RIGHT, Months::Twelve)] {
            let calendar = test.open_with(button);
            let expected = Expected::new(months, output);
            assert_eq!(size(&calendar), expected.size(), "{output:?} {months:?}");
            assert!(calendar.width <= output.0 as u32 - 42);
            assert!(calendar.height <= HEIGHT);
            test.key(ESC);
        }
        test.end();
    }
}

#[test]
fn a_reload_changes_what_a_button_opens() {
    let mut test = views();
    let config = format!(
        "[panel]\nitems = [\"clock\"]\n{CALENDAR}{ENGLISH}[clock]\ncommand = \"calendar:12\"\n"
    );
    test.session.save(&config);
    std::thread::sleep(Duration::from_millis(300));
    test.session.drain();
    let calendar = test.open();
    assert_eq!(
        size(&calendar),
        Expected::new(Months::Twelve, UNTOLD).size()
    );
    test.end();
}

#[test]
fn a_calendar_that_there_is_not_is_an_error_of_the_configuration() {
    let fake = Fake::new();
    let config = fake.file("config.toml");
    std::fs::write(&config, "[clock]\nright_command = \"calendar:6\"\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_specbar"))
        .arg("-c")
        .arg(&config)
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains(":2:17: error: clock.right_command"), "{said}");
}
