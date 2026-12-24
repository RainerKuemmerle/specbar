//! `[[monitor]]` sections, with a compositor played by hand. Its first output is `TEST-1`.

mod common;

use std::time::Duration;

use common::Fake;
use common::session::{Popups, REGISTRY, Request, Session};
use common::{event, global};

/// Of `zwlr_layer_surface_v1`.
const SET_SIZE: u16 = 0;
const SET_ANCHOR: u16 = 1;
const DESTROY: u16 = 7;
/// Anchors: left, top and right.
const LEFT: u32 = 1 | 2 | 4;
const TOP: u32 = 1 | 4 | 8;

const CONFIG: &str = r#"
[panel]
items = ["taskbar"]

[[monitor]]
name = "TEST-2"
position = "top"
size = 30
items = ["clock"]

[[monitor]]
description = "Projector"
bar = false

[[monitor]]
name = "ABSENT-9"
size = 99
"#;

fn start(config: &str) -> Session {
    let popups = Popups {
        config,
        version: None,
    };
    Session::start_all(false, false, None, Fake::new(), popups)
}

/// The object that was bound for the global of this name.
fn bound(requests: &[Request], name: u32) -> u32 {
    let bind = requests
        .iter()
        .find(|r| (r.0, r.1) == (REGISTRY, 0) && r.2[0] == name);
    *bind.expect("not bound").2.last().unwrap()
}

/// Plugs in an output and returns its object and what the bar asked then.
fn plug(s: &mut Session, name: u32, connector: &str, description: &str) -> (u32, Vec<Request>) {
    global(&mut s.peer, REGISTRY, name, "wl_output", 4);
    let output = bound(&s.drain(), name);
    s.describe(output, connector, description);
    (output, s.drain())
}

/// Requests of one object: opcode and arguments.
type Asked = Vec<(u16, Vec<u32>)>;

/// The layer surface made for `output`, if one was, and what was asked of it.
fn layer_of(requests: &[Request], output: u32) -> Option<(u32, Asked)> {
    // `get_layer_surface`: new id, surface, output, layer and namespace.
    let new = requests
        .iter()
        .find(|r| r.1 == 0 && r.2.len() > 3 && r.2[2] == output && r.2[3] == 2)?;
    let layer = new.2[0];
    let asked = requests
        .iter()
        .filter(|r| r.0 == layer)
        .map(|r| (r.1, r.2.clone()))
        .collect();
    Some((layer, asked))
}

#[test]
fn each_monitor_has_the_bar_of_its_section() {
    let mut s = start(CONFIG);
    // The first follows no section.
    let first = s.setup.iter().map(|r| (r.1, r.2.clone()));
    let first: Vec<_> = first.collect();
    assert!(first.contains(&(SET_ANCHOR, vec![LEFT])), "{first:?}");
    assert!(first.contains(&(SET_SIZE, vec![42, 0])), "{first:?}");

    let (second, asked) = plug(&mut s, 20, "TEST-2", "Another (TEST-2)");
    let (layer, asked) = layer_of(&asked, second).expect("no bar");
    assert!(asked.contains(&(SET_ANCHOR, vec![TOP])), "{asked:?}");
    assert!(asked.contains(&(SET_SIZE, vec![0, 30])), "{asked:?}");

    let (third, asked) = plug(&mut s, 21, "TEST-3", "Acme Projector 7 (TEST-3)");
    assert_eq!(layer_of(&asked, third), None);

    // A reload gives the projector a bar and takes the second monitor's away.
    let changed = CONFIG
        .replace("name = \"TEST-2\"", "name = \"TEST-2\"\nbar = false")
        .replace(
            "description = \"Projector\"\nbar = false",
            "description = \"Projector\"\nsize = 50",
        );
    s.drain();
    s.save(&changed);
    std::thread::sleep(Duration::from_millis(500));
    let asked = s.drain();
    assert!(
        asked.iter().any(|r| (r.0, r.1) == (layer, DESTROY)),
        "{asked:?}"
    );
    let (_, asked) = layer_of(&asked, third).expect("no bar");
    assert!(asked.contains(&(SET_SIZE, vec![50, 0])), "{asked:?}");

    // Unplugging says nothing about sections, and nothing goes wrong.
    event(&mut s.peer, REGISTRY, 1, &[21]);
    s.drain();
    let output = s.finish();
    assert!(!output.contains("specbar:"), "{output}");
}

#[test]
fn a_description_that_changes_moves_the_monitor_to_its_section() {
    let mut s = start(CONFIG);
    let (output, asked) = plug(&mut s, 20, "TEST-4", "unknown");
    let (layer, _) = layer_of(&asked, output).expect("no bar");
    s.describe(output, "TEST-4", "A Projector");
    let asked = s.drain();
    assert!(
        asked.iter().any(|r| (r.0, r.1) == (layer, DESTROY)),
        "{asked:?}"
    );
    s.end();
}
