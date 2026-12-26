//! Escape on an open menu: the popup protocol played by hand, with a tray item on a bus of the
//! test's own.

#[path = "common/bus.rs"]
mod bus;
mod common;
#[path = "common/item.rs"]
mod item;

use std::sync::mpsc;

use bus::Bus;
use common::session::{Popups, Session};
use common::{Fake, event};
use item::{App, MENU_PATH, PATH, Spec};

/// `wl_seat.capabilities` of a pointer and a keyboard.
const POINTER_AND_KEYBOARD: u32 = 3;
/// `KEY_ESC` and `KEY_A`.
const ESC: u32 = 1;
const A: u32 = 30;

/// Reads until a popup is asked for, then places it, and returns its `xdg_popup`.
fn popup(session: &mut Session) -> u32 {
    let mut xdg = None;
    loop {
        let request = session.read();
        if (request.0, request.1) == (session.wm_base, 2) {
            session.popup_surfaces.push(request.2[1]);
            xdg = Some(request.2[0]);
        } else if Some(request.0) == xdg && request.1 == 2 {
            let (xdg, popup) = (request.0, request.2[0]);
            event(&mut session.peer, popup, 0, &[42, 0, 100, 100]);
            event(&mut session.peer, xdg, 0, &[7]);
            return popup;
        }
    }
}

fn key(session: &mut Session, keyboard: u32, key: u32, pressed: bool) {
    event(
        &mut session.peer,
        keyboard,
        3,
        &[9, 0, key, u32::from(pressed)],
    );
}

#[test]
fn escape_closes_a_menu_and_nothing_else_does() {
    let Some(bus) = Bus::new() else {
        return;
    };
    let mut fake = Fake::new();
    fake.set_env("DBUS_SESSION_BUS_ADDRESS", &bus.address());
    let mut session = Session::start_all(
        false,
        false,
        None,
        fake,
        Popups {
            config: "[panel]\nitems = [\"tray\"]\n",
            version: Some(6),
        },
    );
    let (stop, stopped) = mpsc::channel::<()>();
    let address = bus.address();
    let application = std::thread::spawn(move || {
        zruntime::block_on(async {
            let spec = Spec {
                title: "an application".to_owned(),
                menu: MENU_PATH.to_owned(),
                ..Spec::default()
            };
            let app = App::new(&address, PATH, spec).await.unwrap();
            let runtime = zruntime::SharedRuntime::current().unwrap();
            // The bar takes the watcher's name once it has a bar to draw on.
            while app.register(&app.unique()).await.is_err() {
                runtime.sleep(std::time::Duration::from_millis(20)).await;
            }
            while stopped.try_recv() == Err(mpsc::TryRecvError::Empty) {
                runtime.sleep(std::time::Duration::from_millis(20)).await;
            }
        });
    });
    // The tooltip shows that the icon is there.
    session.over_y(18);
    popup(&mut session);
    session.button(common::session::RIGHT, true);
    session.button(common::session::RIGHT, false);
    let menu = popup(&mut session);

    let seat = session.seat;
    event(&mut session.peer, seat, 0, &[POINTER_AND_KEYBOARD]);
    session.drain();
    let keyboard = session.keyboard;
    let layer = session.layer_surface;
    let destroyed = |session: &mut Session| session.drain().iter().any(|r| (r.0, r.1) == (menu, 0));
    key(&mut session, keyboard, A, true);
    key(&mut session, keyboard, A, false);
    key(&mut session, keyboard, ESC, false);
    assert!(!destroyed(&mut session), "closed by another key");
    key(&mut session, keyboard, ESC, true);
    let closing = session.drain();
    assert!(
        closing.iter().any(|r| (r.0, r.1) == (menu, 0)),
        "not closed"
    );
    // The keyboard, which the menu of a tray item was opened with, is given back.
    assert!(closing.contains(&(layer, 4, vec![0])), "{closing:?}");
    // And with no menu it does nothing.
    key(&mut session, keyboard, ESC, true);
    assert!(session.drain().iter().all(|r| r.0 != menu));

    stop.send(()).unwrap();
    application.join().unwrap();
    session.end();
}
