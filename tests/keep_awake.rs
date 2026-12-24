//! Keep-awake with a compositor played by hand: which surfaces have an inhibitor, and when.

mod common;

use std::time::Duration;

use common::session::{LEFT, Popups, REGISTRY, Request, Session};
use common::{Fake, global};

/// Of `zwp_idle_inhibit_manager_v1`.
const CREATE: u16 = 1;
/// Of `zwp_idle_inhibitor_v1`.
const DESTROY: u16 = 0;

const CONFIG: &str = "[panel]\nitems = [\"keep-awake\"]\n";

/// The object bound for the global of this name.
fn bound(requests: &[Request], name: u32) -> u32 {
    let bind = requests
        .iter()
        .find(|r| (r.0, r.1) == (REGISTRY, 0) && r.2[0] == name);
    *bind.expect("not bound").2.last().unwrap()
}

/// The inhibitors that `manager` was asked for: object and surface.
fn created(requests: &[Request], manager: u32) -> Vec<(u32, u32)> {
    requests
        .iter()
        .filter(|r| (r.0, r.1) == (manager, CREATE))
        .map(|r| (r.2[0], r.2[1]))
        .collect()
}

fn destroyed(requests: &[Request], inhibitor: u32) -> bool {
    requests.iter().any(|r| (r.0, r.1) == (inhibitor, DESTROY))
}

fn settle(s: &mut Session) -> Vec<Request> {
    std::thread::sleep(Duration::from_millis(500));
    s.drain()
}

fn click(s: &mut Session) -> Vec<Request> {
    s.over_y(5);
    s.button(LEFT, true);
    s.button(LEFT, false);
    s.drain()
}

#[test]
fn every_bar_has_an_inhibitor_while_it_is_on() {
    let popups = Popups {
        config: CONFIG,
        version: None,
    };
    let mut s = Session::start_all(false, false, None, Fake::new(), popups);
    global(&mut s.peer, REGISTRY, 30, "zwp_idle_inhibit_manager_v1", 1);
    let after = s.drain();
    let manager = bound(&after, 30);

    let asked = click(&mut s);
    let first = created(&asked, manager);
    assert_eq!(first.len(), 1, "{asked:?}");
    assert_eq!(first[0].1, s.surface);

    // Another monitor's bar has its own.
    global(&mut s.peer, REGISTRY, 20, "wl_output", 4);
    let mut asked = s.drain();
    s.describe(bound(&asked, 20), "TEST-2", "Second");
    asked.extend(settle(&mut s));
    let second = created(&asked, manager);
    assert_eq!(second.len(), 1, "{asked:?}");
    assert_ne!(second[0].1, s.surface);

    // A reload keeps both.
    s.save(&format!(
        "{CONFIG}[keep_awake]\nactive_color = \"#ff0000\"\n"
    ));
    let asked = settle(&mut s);
    assert!(!destroyed(&asked, first[0].0) && !destroyed(&asked, second[0].0));
    assert_eq!(created(&asked, manager), []);

    // Off.
    let asked = click(&mut s);
    assert!(destroyed(&asked, first[0].0), "{asked:?}");
    assert!(destroyed(&asked, second[0].0), "{asked:?}");

    // On again, and then the button goes: nothing could turn it off any more.
    let asked = click(&mut s);
    let again = created(&asked, manager);
    assert_eq!(again.len(), 2, "{asked:?}");
    s.save("[panel]\nitems = [\"clock\"]\n");
    let asked = settle(&mut s);
    assert!(destroyed(&asked, again[0].0) && destroyed(&asked, again[1].0));
    let output = s.finish();
    assert!(!output.contains("specbar:"), "{output}");
}
