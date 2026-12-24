//! A bar on each edge, against a compositor played by hand: the layer surface it asks for, where
//! its popups go, and what a tray item is told about a click.

#[path = "common/bus.rs"]
mod bus;
mod common;
#[path = "common/item.rs"]
mod item;

use std::sync::mpsc;
use std::time::Duration;

use bus::Bus;
use common::session::{LEFT, Popups, RIGHT, Request, Session};
use common::{Fake, event};
use item::{App, MENU_PATH, PATH, Spec};

/// The thickness of the bars here, and the output they are on.
const SIZE: u32 = 30;
const OUTPUT: (u32, u32) = (1280, 600);

// Of `xdg_positioner`: its anchors and gravities are numbered alike.
const TOP: u32 = 1;
const BOTTOM: u32 = 2;
const LEFTWARD: u32 = 3;
const RIGHTWARD: u32 = 4;
const TOP_LEFT: u32 = 5;
const BOTTOM_LEFT: u32 = 6;
const TOP_RIGHT: u32 = 7;
const BOTTOM_RIGHT: u32 = 8;
const SLIDE: u32 = 1 | 2;
const FLIP_X: u32 = 4;

struct Edge {
    name: &'static str,
    horizontal: bool,
    /// Of the layer surface: top 1, bottom 2, left 4, right 8.
    anchors: u32,
    /// The anchor and the gravity of a tooltip, of a menu or the calendar, and of a submenu.
    tooltip: (u32, u32),
    menu: (u32, u32),
    submenu: (u32, u32),
    /// Where a left click at (10, 10) of the bar is on the output.
    on_output: (u32, u32),
}

const EDGES: [Edge; 4] = [
    Edge {
        name: "left",
        horizontal: false,
        anchors: 1 | 2 | 4,
        tooltip: (RIGHTWARD, RIGHTWARD),
        menu: (TOP_RIGHT, BOTTOM_RIGHT),
        submenu: (TOP_RIGHT, BOTTOM_RIGHT),
        on_output: (10, 10),
    },
    Edge {
        name: "right",
        horizontal: false,
        anchors: 1 | 2 | 8,
        tooltip: (LEFTWARD, LEFTWARD),
        menu: (TOP_LEFT, BOTTOM_LEFT),
        submenu: (TOP_LEFT, BOTTOM_LEFT),
        on_output: (OUTPUT.0 - SIZE + 10, 10),
    },
    Edge {
        name: "top",
        horizontal: true,
        anchors: 1 | 4 | 8,
        tooltip: (BOTTOM, BOTTOM),
        menu: (BOTTOM_LEFT, BOTTOM_RIGHT),
        submenu: (TOP_RIGHT, BOTTOM_RIGHT),
        on_output: (10, 10),
    },
    Edge {
        name: "bottom",
        horizontal: true,
        anchors: 2 | 4 | 8,
        tooltip: (TOP, TOP),
        menu: (TOP_LEFT, TOP_RIGHT),
        submenu: (BOTTOM_RIGHT, TOP_RIGHT),
        on_output: (10, OUTPUT.1 - SIZE + 10),
    },
];

/// A bar on `edge` with `items`, configured to the length of the output.
fn start(edge: &Edge, items: &str, fake: Fake) -> Session {
    let config = format!(
        "[panel]\nposition = \"{}\"\nsize = {SIZE}\nitems = [{items}]\n\
         [menu]\nsubmenu_delay = 0\n",
        edge.name
    );
    let popups = Popups {
        config: &config,
        version: Some(6),
    };
    let mut session = Session::start_all(false, false, None, fake, popups);
    // The current mode, and the thickness left to the bar.
    let mode = [1, OUTPUT.0, OUTPUT.1, 60_000];
    event(&mut session.peer, session.output, 1, &mode);
    let (width, height) = if edge.horizontal {
        (OUTPUT.0, 0)
    } else {
        (0, OUTPUT.1)
    };
    let layer = session.layer_surface;
    event(&mut session.peer, layer, 0, &[2, width, height]);
    session.drain();
    session
}

/// A popup as the bar asked for it.
struct Popup {
    xdg: u32,
    popup: u32,
    surface: u32,
    size: (u32, u32),
    /// `x`, `y`, width and height.
    anchor: [u32; 4],
    direction: (u32, u32),
    adjustment: u32,
}

/// Reads until a popup is asked for, then places it.
fn popup(session: &mut Session) -> Popup {
    let mut seen: Vec<Request> = Vec::new();
    loop {
        let request = session.read();
        seen.push(request);
        let find = |object: u32, opcode: u16| {
            seen.iter()
                .rev()
                .find(|r| (r.0, r.1) == (object, opcode))
                .map(|r| r.2.clone())
        };
        let Some(xdg) = find(session.wm_base, 2) else {
            continue;
        };
        let Some(get) = find(xdg[0], 2) else {
            continue;
        };
        let positioner = get[2];
        let word = |opcode| find(positioner, opcode).unwrap();
        let (size, anchor) = (word(1), word(2));
        let found = Popup {
            xdg: xdg[0],
            popup: get[0],
            surface: xdg[1],
            size: (size[0], size[1]),
            anchor: [anchor[0], anchor[1], anchor[2], anchor[3]],
            direction: (word(3)[0], word(4)[0]),
            adjustment: word(5)[0],
        };
        session.popup_surfaces.push(found.surface);
        let (width, height) = found.size;
        event(&mut session.peer, found.popup, 0, &[0, 0, width, height]);
        event(&mut session.peer, found.xdg, 0, &[7]);
        session.drain();
        return found;
    }
}

/// The pointer enters `surface` at this place.
fn enter(session: &mut Session, surface: u32, (x, y): (u32, u32)) {
    session.pointer(0, &[1, surface, x << 8, y << 8]);
    session.frame();
}

fn click(session: &mut Session, button: u32) {
    session.button(button, true);
    session.button(button, false);
}

/// The anchor spans the bar across.
fn spans_the_bar(edge: &Edge, anchor: [u32; 4]) {
    let [x, y, width, height] = anchor;
    let (from, across) = if edge.horizontal {
        (y, height)
    } else {
        (x, width)
    };
    assert_eq!((from, across), (0, SIZE), "{}", edge.name);
}

#[test]
fn the_surface_is_on_its_edge() {
    for edge in &EDGES {
        let session = start(edge, "\"clock\"", Fake::new());
        let asked = |opcode| {
            let found = session.setup.iter().find(|r| r.1 == opcode);
            found.map(|r| r.2.clone()).unwrap()
        };
        let size = if edge.horizontal {
            [0, SIZE]
        } else {
            [SIZE, 0]
        };
        assert_eq!(asked(0), size, "{}", edge.name);
        assert_eq!(asked(1), [edge.anchors], "{}", edge.name);
        assert_eq!(asked(2), [SIZE], "{}", edge.name);
        session.end();
    }
}

#[test]
fn the_tooltip_and_the_calendar_open_away_from_the_edge() {
    for edge in &EDGES {
        let mut session = start(edge, "\"clock\"", Fake::new());
        let surface = session.surface;
        enter(&mut session, surface, (10, 10));
        let tooltip = popup(&mut session);
        spans_the_bar(edge, tooltip.anchor);
        assert_eq!(tooltip.direction, edge.tooltip, "{}", edge.name);
        assert_eq!(tooltip.adjustment, SLIDE);
        click(&mut session, LEFT);
        let calendar = popup(&mut session);
        spans_the_bar(edge, calendar.anchor);
        assert_eq!(calendar.direction, edge.menu, "{}", edge.name);
        assert_eq!(calendar.adjustment, SLIDE);
        session.end();
    }
}

#[test]
fn menus_and_submenus_and_clicks_on_every_edge() {
    let Some(bus) = Bus::new() else {
        return;
    };
    for edge in &EDGES {
        let mut fake = Fake::new();
        fake.set_env("DBUS_SESSION_BUS_ADDRESS", &bus.address());
        let mut session = start(edge, "\"tray\"", fake);
        let (stop, stopped) = mpsc::channel::<()>();
        let (logged, log) = mpsc::channel();
        let address = bus.address();
        let application = std::thread::spawn(move || {
            zruntime::block_on(async {
                let spec = Spec {
                    title: "an application".to_owned(),
                    menu: MENU_PATH.to_owned(),
                    ..Spec::default()
                };
                let app = App::new(&address, PATH, spec).await.unwrap();
                logged.send(app.log.clone()).unwrap();
                let runtime = zruntime::SharedRuntime::current().unwrap();
                // The bar takes the watcher's name once it has a bar to draw on.
                while app.register(&app.unique()).await.is_err() {
                    runtime.sleep(Duration::from_millis(20)).await;
                }
                while stopped.try_recv() == Err(mpsc::TryRecvError::Empty) {
                    runtime.sleep(Duration::from_millis(20)).await;
                }
            });
        });
        let log = log.recv().unwrap();
        let surface = session.surface;
        // The tooltip shows that the icon is there.
        enter(&mut session, surface, (10, 10));
        popup(&mut session);

        click(&mut session, LEFT);
        let (x, y) = edge.on_output;
        let activated = format!("Activate {x} {y}");
        while !log.lock().unwrap().contains(&activated) {
            std::thread::sleep(Duration::from_millis(10));
            let calls = log.lock().unwrap().clone();
            assert!(
                !calls
                    .iter()
                    .any(|c| c.starts_with("Activate ") && *c != activated),
                "{}: {calls:?}",
                edge.name
            );
        }

        click(&mut session, RIGHT);
        let menu = popup(&mut session);
        spans_the_bar(edge, menu.anchor);
        assert_eq!(menu.direction, edge.menu, "{}", edge.name);
        assert_eq!(menu.adjustment, SLIDE);
        // The last entry of the test item's menu has a submenu.
        let (width, height) = menu.size;
        enter(&mut session, menu.surface, (width / 2, height - 10));
        click(&mut session, LEFT);
        let submenu = popup(&mut session);
        assert_eq!(submenu.direction, edge.submenu, "{}", edge.name);
        assert_eq!(submenu.adjustment, SLIDE | FLIP_X);
        let [x, y, anchor_width, anchor_height] = submenu.anchor;
        assert_eq!((x, anchor_width), (0, width), "{}", edge.name);
        if edge.name == "bottom" {
            // Not below its menu, which ends at the bar.
            assert_eq!((y, anchor_height), (0, height));
        } else {
            assert!(y > height / 2, "{}: {y} of {height}", edge.name);
        }

        stop.send(()).unwrap();
        application.join().unwrap();
        session.end();
    }
}

/// Beside a horizontal bar a menu has the output's height less the bar's thickness; beside a
/// vertical one the bar's own.
#[test]
fn a_long_menu_keeps_to_what_the_bar_leaves() {
    let Some(bus) = Bus::new() else {
        return;
    };
    for (edge, room) in [(&EDGES[0], OUTPUT.1), (&EDGES[3], OUTPUT.1 - SIZE)] {
        let mut fake = Fake::new();
        fake.set_env("DBUS_SESSION_BUS_ADDRESS", &bus.address());
        let mut session = start(edge, "\"tray\"", fake);
        let (stop, stopped) = mpsc::channel::<()>();
        let address = bus.address();
        let application = std::thread::spawn(move || {
            zruntime::block_on(async {
                let spec = Spec {
                    title: "an application".to_owned(),
                    menu: MENU_PATH.to_owned(),
                    menu_kind: "huge".to_owned(),
                    ..Spec::default()
                };
                let app = App::new(&address, PATH, spec).await.unwrap();
                let runtime = zruntime::SharedRuntime::current().unwrap();
                while app.register(&app.unique()).await.is_err() {
                    runtime.sleep(Duration::from_millis(20)).await;
                }
                while stopped.try_recv() == Err(mpsc::TryRecvError::Empty) {
                    runtime.sleep(Duration::from_millis(20)).await;
                }
            });
        });
        let surface = session.surface;
        enter(&mut session, surface, (10, 10));
        popup(&mut session);
        click(&mut session, RIGHT);
        assert_eq!(popup(&mut session).size.1, room, "{}", edge.name);
        stop.send(()).unwrap();
        application.join().unwrap();
        session.end();
    }
}
