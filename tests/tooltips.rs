//! Tooltips: the popup asked of a compositor played by hand.

mod common;

use std::time::Duration;

use common::session::{Popups, REGISTRY, Request, Session};
use common::{Fake, event};

/// Events of a toplevel handle.
const TITLE: u16 = 0;
const CLOSED: u16 = 6;
/// A task of the taskbar is 35 below the one before it.
const FIRST: u32 = 18;
const SECOND: u32 = 53;

const CONFIG: &str = "[panel]\nitems = [\"taskbar\"]\n";

/// A popup as the bar asked for it.
#[derive(Debug)]
struct Popup {
    surface: u32,
    xdg: u32,
    popup: u32,
    size: (u32, u32),
    /// `y` and height of the anchor rectangle.
    anchor: (u32, u32),
}

fn start(config: &str, version: Option<u32>) -> Session {
    let popups = Popups { config, version };
    Session::start_all(true, false, None, Fake::new(), popups)
}

/// Two windows, titled.
fn windows(session: &mut Session) -> [u32; 2] {
    ["one", "a second window with a longer title"].map(|title| {
        let handle = session.open("app", &[]);
        session.text(handle, TITLE, title.as_bytes());
        session.done(handle);
        handle
    })
}

/// The size and the anchor that a positioner was given among `requests`.
fn positioned(requests: &[Request], positioner: u32) -> ((u32, u32), (u32, u32)) {
    let words = |opcode| {
        requests
            .iter()
            .find(|r| (r.0, r.1) == (positioner, opcode))
            .unwrap_or_else(|| panic!("no request {opcode} of the positioner"))
            .2
            .clone()
    };
    let (size, anchor) = (words(1), words(2));
    // To the right, sliding along both axes.
    assert_eq!((words(3), words(4), words(5)), (vec![4], vec![4], vec![3]));
    assert_eq!((anchor[0], anchor[2]), (0, 42));
    ((size[0], size[1]), (anchor[1], anchor[3]))
}

/// The popup that `requests` create, if any.
fn created(session: &mut Session, requests: &[Request]) -> Option<Popup> {
    let find = |object: u32, opcode: u16| {
        requests
            .iter()
            .find(|r| (r.0, r.1) == (object, opcode))
            .map(|r| r.2.clone())
    };
    let xdg = find(session.wm_base, 2)?;
    // Not the surface of the cursor, which is created on the way.
    let surface = xdg[1];
    let compositor = session.compositor;
    assert!(requests.contains(&(compositor, 0, vec![surface])));
    let get = find(xdg[0], 2)?;
    let (popup, parent, positioner) = (get[0], get[1], get[2]);
    assert_eq!(parent, 0);
    assert_eq!(find(session.layer_surface, 5)?, [popup]);
    // An input region with nothing in it.
    let region = find(session.compositor, 1)?[0];
    assert_eq!(find(surface, 5)?, [region]);
    assert!(find(region, 1).is_none());
    // Committed without a buffer.
    assert!(find(surface, 6).is_some() && find(surface, 1).is_none());
    session.popup_surfaces.push(surface);
    let (size, anchor) = positioned(requests, positioner);
    Some(Popup {
        surface,
        xdg: xdg[0],
        popup,
        size,
        anchor,
    })
}

fn draws(requests: &[Request], surface: u32) -> bool {
    requests.iter().any(|r| (r.0, r.1) == (surface, 1))
}

fn destroyed(requests: &[Request], popup: &Popup) -> bool {
    let has = |object| requests.iter().any(|r| (r.0, r.1) == (object, 0));
    let all = [popup.popup, popup.xdg, popup.surface].map(has);
    assert!(all.iter().all(|d| *d) || !all.iter().any(|d| *d), "{all:?}");
    all[0]
}

/// The compositor places the popup; the bar then has to draw it.
fn configure(session: &mut Session, popup: &Popup) -> Vec<Request> {
    let (width, height) = popup.size;
    event(&mut session.peer, popup.popup, 0, &[42, 0, width, height]);
    event(&mut session.peer, popup.xdg, 0, &[7]);
    let seen = session.drain();
    assert!(seen.contains(&(popup.xdg, 4, vec![7])), "not acknowledged");
    assert!(draws(&seen, popup.surface), "not drawn: {seen:?}");
    seen
}

/// Hovers the task at height `y` and returns the popup that results.
fn hover(session: &mut Session, y: u32) -> Popup {
    session.over_y(y);
    let seen = session.drain();
    let popup = created(session, &seen).expect("no popup");
    configure(session, &popup);
    popup
}

fn motion(session: &mut Session, y: u32) {
    session.pointer(2, &[0, 20 << 8, y << 8]);
    session.frame();
}

fn leave(session: &mut Session) {
    let surface = session.surface;
    session.pointer(1, &[3, surface]);
    session.frame();
}

/// The token, size and anchor of a reposition among `requests`.
fn repositioned(requests: &[Request], popup: &Popup) -> (u32, (u32, u32), (u32, u32)) {
    let request = requests
        .iter()
        .find(|r| (r.0, r.1) == (popup.popup, 2))
        .unwrap_or_else(|| panic!("not repositioned: {requests:?}"));
    let (size, anchor) = positioned(requests, request.2[0]);
    (request.2[1], size, anchor)
}

#[test]
fn shown_replaced_updated_and_hidden() {
    let mut session = start(CONFIG, Some(3));
    let [first, _] = windows(&mut session);
    session.drain();
    let mut popup = hover(&mut session, FIRST);
    assert_eq!(popup.anchor, (1, 34));

    // Replaced by the next item's: the same popup, moved, and drawn only once it is there.
    motion(&mut session, SECOND);
    let seen = session.drain();
    assert!(created(&mut session, &seen).is_none());
    assert!(!destroyed(&seen, &popup) && !draws(&seen, popup.surface));
    let (token, size, anchor) = repositioned(&seen, &popup);
    assert_eq!(anchor, (36, 34));
    assert!(size.0 > popup.size.0, "{size:?}");
    popup.size = size;
    event(&mut session.peer, popup.popup, 2, &[token]);
    configure(&mut session, &popup);

    motion(&mut session, FIRST);
    let (token, size, _) = repositioned(&session.drain(), &popup);
    popup.size = size;
    event(&mut session.peer, popup.popup, 2, &[token]);
    configure(&mut session, &popup);

    // A new title, of another size, then of the same.
    session.text(first, TITLE, b"one and a lot more");
    session.done(first);
    let (token, size, _) = repositioned(&session.drain(), &popup);
    assert!(size.0 > popup.size.0);
    popup.size = size;
    event(&mut session.peer, popup.popup, 2, &[token]);
    configure(&mut session, &popup);
    session.text(first, TITLE, b"one and a lot mroe");
    session.done(first);
    let seen = session.drain();
    assert!(draws(&seen, popup.surface));
    assert!(!seen.iter().any(|r| (r.0, r.1) == (popup.popup, 2)));

    leave(&mut session);
    assert!(destroyed(&session.drain(), &popup));
    session.end();
}

#[test]
fn a_click_and_the_wheel_hide_until_the_pointer_moves() {
    let mut session = start(CONFIG, Some(3));
    windows(&mut session);
    session.drain();
    let popup = hover(&mut session, FIRST);
    session.button(common::session::LEFT, true);
    assert!(destroyed(&session.drain(), &popup));
    session.button(common::session::LEFT, false);
    let seen = session.drain();
    assert!(created(&mut session, &seen).is_none());

    motion(&mut session, FIRST + 1);
    let seen = session.drain();
    let popup = created(&mut session, &seen).expect("not shown again");
    configure(&mut session, &popup);

    // one notch down
    session.pointer(9, &[0, 120]);
    session.pointer(4, &[0, 0, 15 * 256]);
    session.frame();
    assert!(destroyed(&session.drain(), &popup));
    session.end();
}

#[test]
fn popup_done_is_final_until_the_pointer_moves() {
    let mut session = start(CONFIG, Some(3));
    windows(&mut session);
    session.drain();
    let popup = hover(&mut session, FIRST);
    event(&mut session.peer, popup.popup, 1, &[]);
    let seen = session.drain();
    assert!(destroyed(&seen, &popup));
    assert!(created(&mut session, &seen).is_none());
    motion(&mut session, FIRST + 1);
    let seen = session.drain();
    assert!(created(&mut session, &seen).is_some());
    session.end();
}

#[test]
fn gone_with_its_window_and_nothing_on_empty_space() {
    let mut session = start(CONFIG, Some(3));
    let [_, second] = windows(&mut session);
    session.drain();
    let popup = hover(&mut session, SECOND);
    event(&mut session.peer, second, CLOSED, &[]);
    assert!(destroyed(&session.drain(), &popup));
    motion(&mut session, 200);
    let seen = session.drain();
    assert!(created(&mut session, &seen).is_none());
    session.end();
}

#[test]
fn gone_with_its_bar_and_before_it() {
    let mut session = start(CONFIG, Some(3));
    windows(&mut session);
    session.drain();
    let popup = hover(&mut session, FIRST);
    let name = session.output_name;
    event(&mut session.peer, REGISTRY, 1, &[name]);
    let seen = session.drain();
    assert!(destroyed(&seen, &popup));
    let at = |object, opcode| seen.iter().position(|r| (r.0, r.1) == (object, opcode));
    let layer_surface = session.layer_surface;
    assert!(at(popup.popup, 0) < at(layer_surface, 7), "{seen:?}");
    session.end();
}

#[test]
fn replaced_by_a_new_one_without_reposition() {
    let mut session = start(CONFIG, Some(2));
    windows(&mut session);
    session.drain();
    let popup = hover(&mut session, FIRST);
    motion(&mut session, SECOND);
    let seen = session.drain();
    assert!(destroyed(&seen, &popup));
    let next = created(&mut session, &seen).expect("no new popup");
    assert_eq!(next.anchor, (36, 34));
    configure(&mut session, &next);
    session.end();
}

#[test]
fn delays_to_show_and_hide() {
    let config = format!("{CONFIG}[tooltip]\nshow_delay = 600\nhide_delay = 600\n");
    let mut session = start(&config, Some(3));
    windows(&mut session);
    session.drain();
    session.over_y(FIRST);
    let seen = session.drain();
    assert!(created(&mut session, &seen).is_none(), "too early");
    std::thread::sleep(Duration::from_millis(700));
    let seen = session.drain();
    let popup = created(&mut session, &seen).expect("not after the delay");
    configure(&mut session, &popup);

    leave(&mut session);
    assert!(!destroyed(&session.drain(), &popup), "too early");
    std::thread::sleep(Duration::from_millis(700));
    assert!(destroyed(&session.drain(), &popup));
    session.end();
}

#[test]
fn the_clock_ticks_while_its_tooltip_is_open() {
    let config = "[panel]\nitems = [\"clock\"]\n";
    let popups = Popups {
        config,
        version: Some(3),
    };
    let mut session = Session::start_all(false, false, None, Fake::new(), popups);
    session.drain();
    let popup = hover(&mut session, FIRST);
    let mut ticks = 0;
    for _ in 0..3 {
        std::thread::sleep(Duration::from_millis(700));
        ticks += usize::from(draws(&session.drain(), popup.surface));
    }
    assert!(ticks >= 2, "{ticks}");
    leave(&mut session);
    assert!(destroyed(&session.drain(), &popup));
    session.end();
}

#[test]
fn no_tooltips_without_the_protocol() {
    let mut session = start(CONFIG, None);
    windows(&mut session);
    session.drain();
    session.over_y(FIRST);
    let seen = session.drain();
    // Only the popup has a region.
    assert!(!seen.iter().any(|r| (r.0, r.1) == (session.compositor, 1)));
    session.end();
}
