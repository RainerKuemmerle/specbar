//! The configuration file changes while the bar runs, with a compositor played by hand.

mod common;

use std::time::Duration;

use common::Fake;
use common::session::{HEIGHT, MANAGER_NAME, Popups, REGISTRY, Request, Session};

/// Of `zwlr_layer_surface_v1`.
const SET_SIZE: u16 = 0;
const SET_ANCHOR: u16 = 1;
const SET_EXCLUSIVE_ZONE: u16 = 2;
const ACK_CONFIGURE: u16 = 6;
const DESTROY: u16 = 7;
/// Of `wl_surface` and the window list.
const COMMIT: u16 = 6;
const STOP: u16 = 0;
/// Longer than a change takes to be read.
const SETTLED: Duration = Duration::from_millis(500);

const TASKBAR: &str = "[panel]\nitems = [\"taskbar\"]\n";
const CLOCK: &str = "[panel]\nitems = [\"clock\"]\n";

fn start(config: &str) -> Session {
    let popups = Popups {
        config,
        version: None,
    };
    Session::start_all(true, false, None, Fake::new(), popups)
}

/// What the bar asks for once it has had time to read the file.
fn after(session: &mut Session, config: &str) -> Vec<Request> {
    session.drain();
    session.save(config);
    std::thread::sleep(SETTLED);
    session.drain()
}

fn of(requests: &[Request], object: u32) -> Vec<(u16, Vec<u32>)> {
    requests
        .iter()
        .filter(|r| r.0 == object)
        .map(|r| (r.1, r.2.clone()))
        .collect()
}

fn descriptors(session: &Session) -> usize {
    std::fs::read_dir(format!("/proc/{}/fd", session.bar.pid()))
        .unwrap()
        .count()
}

#[test]
fn another_edge_and_size_move_the_bar_without_making_it_anew() {
    let mut s = start(TASKBAR);
    let layer = s.layer_surface;
    // The other side, as wide: nothing to wait for.
    let right = format!("{TASKBAR}position = \"right\"\n");
    let asked = of(&after(&mut s, &right), layer);
    let anchor = (SET_ANCHOR, vec![1 | 2 | 8]);
    assert!(asked.contains(&anchor), "{asked:?}");
    assert!(!asked.iter().any(|r| r.0 == DESTROY), "{asked:?}");

    let top = format!("{TASKBAR}position = \"top\"\nsize = 30\n");
    let asked = of(&after(&mut s, &top), layer);
    for request in [
        (SET_ANCHOR, vec![1 | 4 | 8]),
        (SET_SIZE, vec![0, 30]),
        (SET_EXCLUSIVE_ZONE, vec![30]),
    ] {
        assert!(asked.contains(&request), "{request:?} of {asked:?}");
    }
    // Drawn once the new size is configured, and not before.
    common::event(&mut s.peer, layer, 0, &[2, HEIGHT, 30]);
    let drawn = s.drain();
    assert!(of(&drawn, layer).contains(&(ACK_CONFIGURE, vec![2])));
    assert!(of(&drawn, s.surface).iter().any(|r| r.0 == COMMIT));
    s.end();
}

#[test]
fn a_change_of_nothing_and_a_mistake_change_nothing() {
    let mut s = start(TASKBAR);
    let same = format!("# a comment\n{TASKBAR}size = 42\n");
    assert_eq!(after(&mut s, &same), []);
    // Only the sign is drawn: the bar stays where and as it is.
    let (layer, surface) = (s.layer_surface, s.surface);
    let signed = |requests: Vec<Request>| {
        assert!(of(&requests, layer).is_empty(), "{requests:?}");
        assert!(of(&requests, surface).iter().any(|r| r.0 == COMMIT));
    };
    signed(after(&mut s, "[panel\n"));
    // The same mistake saved again is not reported again.
    assert_eq!(after(&mut s, "[panel\n"), []);
    // Another one looks the same on the bar.
    assert_eq!(after(&mut s, "[panel]\nsize = \"wide\"\n"), []);
    // A named file that is gone is a mistake too.
    s.drain();
    std::fs::remove_file(s.fake.file("config.toml")).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(s.drain(), []);
    let narrow = format!("{TASKBAR}size = 30\n");
    let asked = of(&after(&mut s, &narrow), s.layer_surface);
    assert!(asked.contains(&(SET_SIZE, vec![30, 0])), "{asked:?}");
    let output = s.finish();
    assert_eq!(output.matches("config.toml:1:").count(), 1, "{output}");
    assert_eq!(output.matches("config.toml:2:8:").count(), 1, "{output}");
    assert_eq!(output.matches("No such file").count(), 1, "{output}");
    assert_eq!(
        output.lines().filter(|l| l.starts_with("specbar:")).count(),
        3,
        "{output}"
    );
}

#[test]
fn modules_start_and_stop_with_the_items() {
    let mut s = start(TASKBAR);
    let window = s.open("a", &[]);
    s.drain();
    let manager = s.manager;
    let asked = after(&mut s, CLOCK);
    assert!(of(&asked, manager).contains(&(STOP, vec![])), "{asked:?}");
    assert!(asked.iter().any(|r| r.0 == window), "{asked:?}");
    // Its late events are of no account.
    s.text(window, 0, b"late");
    s.done(window);
    let asked = after(&mut s, TASKBAR);
    let bind = asked.iter().find(|r| (r.0, r.1) == (REGISTRY, 0));
    let words = &bind.unwrap_or_else(|| panic!("not bound: {asked:?}")).2;
    // Name, interface as a string, version and id.
    let name: Vec<u8> = words[2..words.len() - 2]
        .iter()
        .flat_map(|w| w.to_ne_bytes())
        .collect();
    assert!(name.starts_with(MANAGER_NAME.as_bytes()));
    s.end();
}

#[test]
fn hundreds_of_reloads_leave_nothing_behind() {
    let mut s = start(TASKBAR);
    s.open("a", &[]);
    let tall = format!("{CLOCK}size = 50\n");
    // Once each way first, for what is opened once.
    after(&mut s, &tall);
    after(&mut s, TASKBAR);
    let before = descriptors(&s);
    for round in 0..100 {
        s.save(if round % 2 == 0 { &tall } else { TASKBAR });
        std::thread::sleep(Duration::from_millis(130));
        s.drain();
    }
    after(&mut s, TASKBAR);
    assert_eq!(descriptors(&s), before);
    s.end();
}

#[test]
fn the_theme_file_in_use_is_watched_too() {
    let mut s = start(TASKBAR);
    let surface = s.surface;
    let themes = s.fake.file("themes");
    std::fs::create_dir(&themes).unwrap();
    let theme = |colour: &str| {
        let text = format!("[palette]\nsurface = \"{colour}\"\n");
        std::fs::write(themes.join("mine.toml"), text).unwrap();
    };
    let drawn = |requests: Vec<Request>| of(&requests, surface).iter().any(|r| r.0 == COMMIT);
    let named = format!("theme = \"mine\"\n{TASKBAR}");

    // Named before it is there: a mistake, which its creation puts right.
    // With the sign on the bar as it was.
    assert!(drawn(after(&mut s, &named)));
    theme("#ff0000");
    std::thread::sleep(SETTLED);
    assert!(drawn(s.drain()), "the theme that appeared");
    theme("#00ff00");
    std::thread::sleep(SETTLED);
    assert!(drawn(s.drain()), "the theme that changed");

    // Another theme: the file is no longer of account.
    assert!(drawn(after(&mut s, TASKBAR)));
    theme("#0000ff");
    std::thread::sleep(SETTLED);
    assert_eq!(s.drain(), []);
    let output = s.finish();
    assert_eq!(output.matches("unknown theme").count(), 1, "{output}");
}

#[test]
fn a_bad_file_is_told_by_a_sign_until_the_file_is_right() {
    let popups = Popups {
        config: TASKBAR,
        version: Some(3),
    };
    let mut s = Session::start_all(true, false, None, Fake::new(), popups);
    s.drain();
    let (surface, layer, wm_base) = (s.surface, s.layer_surface, s.wm_base);
    let drawn = move |requests: &[Request]| of(requests, surface).iter().any(|r| r.0 == COMMIT);
    // A popup is asked of the shell by its opcode 2, and ends with its own opcode 0.
    let popup = move |requests: &[Request]| {
        let mut asked = requests.iter().filter(|r| (r.0, r.1) == (wm_base, 2));
        asked.next().map(|r| r.2[0])
    };
    let onto = |s: &mut Session, x: u32, y: u32| {
        s.pointer(0, &[1, surface, x << 8, y << 8]);
        s.frame();
        std::thread::sleep(Duration::from_millis(100));
        s.drain()
    };
    // Where the sign would be, a bar with a right file has nothing to say.
    assert_eq!(popup(&onto(&mut s, 5, 5)), None);
    s.pointer(1, &[2, surface]);
    s.frame();

    let bad = format!("{TASKBAR}sise = 30\nwidht = 1\n");
    let asked = after(&mut s, &bad);
    assert!(drawn(&asked) && of(&asked, layer).is_empty(), "{asked:?}");
    let asked = onto(&mut s, 5, 5);
    let shown = popup(&asked).expect("the sign's tooltip");
    // A click on the sign puts the tooltip away and opens the window of the mistakes, which
    // `mistakes_window.rs` looks at. No window of the taskbar is touched.
    s.button(common::session::LEFT, true);
    s.button(common::session::LEFT, false);
    let clicked = s.drain();
    assert!(clicked.iter().all(|r| r.0 < common::session::SERVER));
    assert!(of(&clicked, shown).iter().any(|r| r.0 == 0), "{clicked:?}");
    assert!(popup(&clicked).is_some(), "{clicked:?}");
    s.pointer(1, &[3, surface]);
    s.frame();
    s.drain();

    // Right again, and the same as what runs: the sign goes.
    let asked = after(&mut s, &format!("# as it was\n{TASKBAR}"));
    // The window goes too, and with it the keyboard that the bar had for it.
    let given_back = (4, vec![0]);
    assert!(drawn(&asked), "{asked:?}");
    assert_eq!(of(&asked, layer), [given_back], "{asked:?}");
    assert_eq!(popup(&onto(&mut s, 5, 5)), None);
    let output = s.finish();
    assert_eq!(output.matches("error: ").count(), 2, "{output}");
    assert!(
        output.contains("config.toml:3:1: error: panel.sise"),
        "{output}"
    );
}

#[test]
fn round_corners_come_and_go_with_the_file() {
    let with =
        |radius: u32| format!("{TASKBAR}[background.box]\nfill = \"#181818\"\nradius = {radius}\n");
    let mut s = start(&with(0));
    let (layer, surface) = (s.layer_surface, s.surface);
    // Drawn anew, on the bar as it is.
    let redrawn = |requests: Vec<Request>| {
        assert!(of(&requests, layer).is_empty(), "{requests:?}");
        assert!(of(&requests, surface).iter().any(|r| r.0 == COMMIT));
    };
    redrawn(after(&mut s, &with(8)));
    assert_eq!(after(&mut s, &with(8)), []);
    redrawn(after(&mut s, &with(0)));
    s.end();
}
