//! The window of the configuration's mistakes in a running bar: the popup asked of a compositor
//! played by hand. The size the bar asks for is checked against the layout the bar uses, of the
//! file as it is.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::session::{LEFT, MIDDLE, Popups, RIGHT, Request, Session};
use common::{Fake, event, global, threads_and_sleeps};
use specbar::config::Config;
use specbar::i18n::Words;
use specbar::mistakes::{self, List, Looks, View};
use specbar::paint::UNSCALED;
use specbar::text::Text;

/// `wl_seat.capabilities` of a pointer and a keyboard.
const POINTER_AND_KEYBOARD: u32 = 3;
/// Of `xdg_popup`, `wl_surface`, the layer surface and `xdg_positioner`.
const DESTROY: u16 = 0;
const COMMIT: u16 = 6;
const REPOSITION: u16 = 2;
const KEYBOARD_INTERACTIVITY: u16 = 4;
const GET_POPUP: u16 = 5;
const SET_SIZE: u16 = 1;
const ESC: u32 = 1;
/// The thickness of the bar and the output it is on, tall enough for some thirty mistakes.
const SIZE: u32 = 42;
const OUTPUT: (u32, u32) = (1280, 3000);
/// On the sign, at the start of the bar, and on the button that lies below it there.
const SIGN: (u32, u32) = (10, 10);
/// On the button beside the sign, and on the clock after it.
const BUTTON: (u32, u32) = (21, 25);
const CLOCK: (u32, u32) = (21, 55);
/// Longer than a change takes to be read.
const SETTLED: Duration = Duration::from_millis(500);

/// A button under the sign, which writes into `RAN`, and the clock at the end, whose text never
/// changes.
const GOOD: &str = "[panel]\nitems = [\"button:a\", \"clock\"]\n\
    [button.a]\nglyph = \"a\"\ncommand = \"echo ran >> 'RAN'\"\n\
    [clock]\nlines = [{ format = \"Mon 1\", font = \"monospace 8\" }, { format = \"12:34\", font = \"monospace 9\" }]\n";

/// A file with `count` unknown keys, the one at `long` with a longer name.
fn bad(count: usize, long: Option<usize>) -> String {
    let keys: String = (0..count)
        .map(|n| {
            let more = if long == Some(n) {
                "_with_a_much_longer_name_than_the_others_have"
            } else {
                ""
            };
            format!("key{n}{more} = 1\n")
        })
        .collect();
    format!("[panel]\n{keys}")
}

/// A popup that grabs, as the bar asked for it.
struct Window {
    surface: u32,
    xdg: u32,
    popup: u32,
    size: (u32, u32),
    /// Where it was asked for: the layer surface.
    of: u32,
}

struct Test {
    session: Session,
    keyboard: u32,
    path: PathBuf,
    ran: PathBuf,
    good: String,
}

impl Test {
    /// A bar with a good file, and `version` of the popup's protocol.
    fn start(version: u32) -> Self {
        let mut fake = Fake::new();
        let ran = fake.file("ran");
        let path = fake.file("config.toml");
        fake.set_env("PATH", "/usr/bin:/bin");
        let good = GOOD.replace("RAN", ran.to_str().unwrap());
        let popups = Popups {
            config: &good,
            version: Some(version),
        };
        let mut session = Session::start_all(false, false, None, fake, popups);
        // The current mode, and the whole height for the bar.
        let mode = [1, OUTPUT.0, OUTPUT.1, 60_000];
        event(&mut session.peer, session.output, 1, &mode);
        let layer = session.layer_surface;
        event(&mut session.peer, layer, 0, &[2, SIZE, OUTPUT.1]);
        let seat = session.seat;
        event(&mut session.peer, seat, 0, &[POINTER_AND_KEYBOARD]);
        session.drain();
        let keyboard = session.keyboard;
        Self {
            session,
            keyboard,
            path,
            ran,
            good,
        }
    }

    /// Saves and returns what the bar did once it has read the file.
    fn save(&mut self, config: &str) -> Vec<Request> {
        self.session.drain();
        self.session.save(config);
        std::thread::sleep(SETTLED);
        self.session.drain()
    }

    /// The window of the file as it is, as the bar lays it out.
    fn layout(&self) -> View {
        let running = Config::parse(&self.good).unwrap();
        let report = Config::load(Some(&self.path)).expect_err("a mistake");
        let looks = Looks {
            menu: &running.menu,
            alert: running.alert_color,
        };
        let command = format!("specbar --check -c {}", self.path.display());
        mistakes::view(
            looks,
            &Words::english(),
            &command,
            &List::new(&report),
            ((OUTPUT.0 - SIZE) as i32, OUTPUT.1 as i32),
            UNSCALED,
            &mut Text::default(),
        )
    }

    fn size(&self) -> (u32, u32) {
        let size = self.layout().size;
        (size.0 as u32, size.1 as u32)
    }

    fn click_on(&mut self, surface: u32, at: (u32, u32), button: u32) -> Vec<Request> {
        self.session.pointer(0, &[1, surface, at.0 << 8, at.1 << 8]);
        self.session.frame();
        self.session.button(button, true);
        self.session.button(button, false);
        self.session.drain()
    }

    fn click(&mut self, at: (u32, u32), button: u32) -> Vec<Request> {
        self.click_on(self.session.surface, at, button)
    }

    /// The popup that grabs among `requests`, if any.
    fn asked_for(&self, requests: &[Request]) -> Option<Window> {
        let find = |object: u32, opcode: u16| {
            requests
                .iter()
                .find(|r| (r.0, r.1) == (object, opcode))
                .map(|r| r.2.clone())
        };
        // A tooltip is a popup too: the window is the one that grabs.
        let (xdg, get) = requests
            .iter()
            .filter(|r| (r.0, r.1) == (self.session.wm_base, 2))
            .filter_map(|r| Some((r.2.clone(), find(r.2[0], 2)?)))
            .find(|(_, get)| find(get[0], 1).is_some())?;
        let size = find(get[2], SET_SIZE)?;
        let of = requests
            .iter()
            .find(|r| r.1 == GET_POPUP && r.2 == [get[0]])?;
        Some(Window {
            surface: xdg[1],
            xdg: xdg[0],
            popup: get[0],
            size: (size[0], size[1]),
            of: of.0,
        })
    }

    /// Places the popup as asked, and sees it drawn.
    fn place(&mut self, window: &Window) {
        self.session.popup_surfaces.push(window.surface);
        let size = [0, 0, window.size.0, window.size.1];
        event(&mut self.session.peer, window.popup, 0, &size);
        event(&mut self.session.peer, window.xdg, 0, &[7]);
        let drawn = self.session.drain();
        assert!(draws(&drawn, window), "the window is not drawn");
    }

    /// Clicks the sign, places the window and moves the pointer onto it.
    fn open(&mut self) -> Window {
        let requests = self.click(SIGN, LEFT);
        let window = self.asked_for(&requests).expect("no window");
        let layer = self.session.layer_surface;
        // It asks for the keyboard, for Escape.
        let keyboard = (layer, KEYBOARD_INTERACTIVITY, vec![1]);
        assert!(requests.contains(&keyboard), "{requests:?}");
        self.place(&window);
        let surface = self.session.surface;
        self.session.pointer(1, &[1, surface]);
        window
    }

    fn key(&mut self, key: u32) -> Vec<Request> {
        let keyboard = self.keyboard;
        for state in [1, 0] {
            event(&mut self.session.peer, keyboard, 3, &[9, 0, key, state]);
        }
        self.session.drain()
    }

    /// Saves, and reads until the window has been moved to the size of the new file and drawn.
    fn moved(&mut self, config: &str, window: &mut Window) {
        self.session.drain();
        self.session.save(config);
        let want = self.size();
        assert_ne!(want, window.size, "a size to tell the change by");
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut requests = Vec::new();
        let token = loop {
            assert!(Instant::now() < deadline, "not repositioned");
            requests.extend(self.session.drain());
            assert!(!closed(&requests, window), "closed");
            // A save read between two others has a size of its own on the way.
            let asked = requests
                .iter()
                .filter(|r| (r.0, r.1) == (window.popup, REPOSITION))
                .find(|r| {
                    let size = requests.iter().find(|q| (q.0, q.1) == (r.2[0], SET_SIZE));
                    size.map(|s| (s.2[0], s.2[1])) == Some(want)
                });
            if let Some(r) = asked {
                break r.2[1];
            }
        };
        window.size = want;
        event(&mut self.session.peer, window.popup, 2, &[token]);
        let at = [0, 0, want.0, want.1];
        event(&mut self.session.peer, window.popup, 0, &at);
        event(&mut self.session.peer, window.xdg, 0, &[8]);
        assert!(draws(&self.session.drain(), window), "not drawn again");
    }

    fn ran(&self) -> usize {
        std::thread::sleep(Duration::from_millis(300));
        let ran = std::fs::read_to_string(&self.ran).unwrap_or_default();
        ran.lines().count()
    }
}

fn draws(requests: &[Request], window: &Window) -> bool {
    requests
        .iter()
        .any(|r| (r.0, r.1) == (window.surface, COMMIT))
}

fn closed(requests: &[Request], window: &Window) -> bool {
    requests
        .iter()
        .any(|r| (r.0, r.1) == (window.popup, DESTROY))
}

#[test]
fn a_click_on_the_sign_opens_it_and_every_way_of_closing_works() {
    let mut test = Test::start(6);
    // Without a mistake there is no sign, and the button is clicked.
    let requests = test.click(SIGN, LEFT);
    assert!(test.asked_for(&requests).is_none());
    assert_eq!(test.ran(), 1);
    // It never opens by itself.
    let requests = test.save(&bad(3, None));
    assert!(test.asked_for(&requests).is_none(), "{requests:?}");

    let layer = test.session.layer_surface;
    // Other buttons and the wheel on the sign do nothing.
    for button in [RIGHT, MIDDLE] {
        let requests = test.click(SIGN, button);
        assert!(test.asked_for(&requests).is_none(), "button {button}");
    }
    let requests = test.session.drain();
    assert!(test.asked_for(&requests).is_none());

    // Escape.
    let window = test.open();
    assert_eq!(window.size, test.size());
    assert_eq!(window.of, layer);
    let requests = test.key(ESC);
    assert!(closed(&requests, &window), "escape");
    let given_back = (layer, KEYBOARD_INTERACTIVITY, vec![0]);
    assert!(requests.contains(&given_back), "{requests:?}");
    // The compositor, for a click elsewhere.
    let window = test.open();
    event(&mut test.session.peer, window.popup, 1, &[]);
    assert!(closed(&test.session.drain(), &window), "popup_done");
    // The sign again: it closes, and the release does not open another.
    let window = test.open();
    let requests = test.click(SIGN, LEFT);
    assert!(closed(&requests, &window), "a click on the sign");
    assert!(test.asked_for(&requests).is_none(), "opened again");
    // Elsewhere on the bar, on the button below the sign: it closes, and the button is not.
    let window = test.open();
    assert!(closed(&test.click(BUTTON, LEFT), &window), "elsewhere");
    // A click inside does nothing: there is nothing to click.
    let window = test.open();
    let requests = test.click_on(window.surface, (20, 20), LEFT);
    assert!(!closed(&requests, &window), "a click inside");
    assert!(test.asked_for(&requests).is_none());
    assert!(closed(&test.key(ESC), &window));

    // Nothing of this reached the button under the sign, which a click beside the sign does.
    assert_eq!(test.ran(), 1);
    test.click(BUTTON, LEFT);
    assert_eq!(test.ran(), 2);
    test.session.end();
}

#[test]
fn it_follows_the_file_and_goes_once_that_is_right() {
    let mut test = Test::start(6);
    test.save(&bad(3, None));
    let mut window = test.open();

    // More mistakes: moved to the new size and drawn again.
    test.moved(&bad(30, None), &mut window);
    // The same mistakes saved again: nothing at all, also with a comment before nothing.
    let requests = test.save(&bad(30, None));
    assert_eq!(requests, []);
    // A change in the 25th, which the message on standard error does not have.
    test.moved(&bad(30, Some(24)), &mut window);
    // One in a mistake that keeps the size: drawn again without moving.
    let requests = test.save(&bad(30, Some(24)).replace("key3 ", "keyz "));
    assert!(draws(&requests, &window), "{requests:?}");
    assert!(
        !requests
            .iter()
            .any(|r| (r.0, r.1) == (window.popup, REPOSITION))
    );
    // Several saves in a row end with the last one.
    for n in 4..8 {
        test.session.save(&bad(n, None));
    }
    test.moved(&bad(2, None), &mut window);

    // Right again: it goes, and the sign with it.
    let good = test.good.replace("glyph = \"a\"", "glyph = \"b\"");
    assert!(closed(&test.save(&good), &window), "a good file");
    let requests = test.click(SIGN, LEFT);
    assert!(test.asked_for(&requests).is_none());

    // Right again with what is in use, so that nothing is to be applied.
    test.save(&good);
    test.save(&bad(3, None));
    let window = test.open();
    assert!(closed(&test.save(&good), &window), "the file in use");

    // A removed file is a mistake of its own.
    test.save(&bad(30, None));
    let window = test.open();
    std::fs::remove_file(&test.path).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut requests = Vec::new();
    while !requests
        .iter()
        .any(|r: &Request| (r.0, r.1) == (window.popup, REPOSITION))
    {
        assert!(Instant::now() < deadline, "not repositioned");
        requests.extend(test.session.drain());
    }
    assert!(!closed(&requests, &window));
    test.session.end();
}

#[test]
fn a_theme_file_that_becomes_wrong_or_right_counts_as_the_file_does() {
    let mut test = Test::start(6);
    let theme = test.path.with_file_name("themes").join("mine.toml");
    std::fs::create_dir(theme.parent().unwrap()).unwrap();
    std::fs::write(&theme, "[palette]\n").unwrap();
    test.good = format!("theme = \"mine\"\n{}", test.good);
    let good = test.good.clone();
    test.save(&good);

    // The window shows the running configuration's looks: the theme's file is read for it.
    std::fs::write(&theme, "[palette]\ntext = 5\n").unwrap();
    std::thread::sleep(SETTLED);
    let requests = test.click(SIGN, LEFT);
    let window = test.asked_for(&requests).expect("no window");
    test.place(&window);
    std::fs::write(&theme, "[palette]\n").unwrap();
    std::thread::sleep(SETTLED);
    assert!(closed(&test.session.drain(), &window), "a right theme");
    test.session.end();
}

#[test]
fn an_old_compositor_closes_it_instead_of_moving_it() {
    let mut test = Test::start(2);
    test.save(&bad(3, None));
    let window = test.open();
    assert!(closed(&test.save(&bad(30, None)), &window));
    let window = test.open();
    assert_eq!(window.size, test.size());
    test.session.end();
}

#[test]
fn one_popup_at_a_time() {
    let mut test = Test::start(6);
    test.save(&bad(3, None));
    let window = test.open();
    // A click on the clock closes the window only, and the next opens the calendar.
    let requests = test.click(CLOCK, LEFT);
    assert!(closed(&requests, &window));
    assert!(test.asked_for(&requests).is_none());
    let requests = test.click(CLOCK, LEFT);
    let calendar = test.asked_for(&requests).expect("no calendar");
    // And the other way round.
    let requests = test.click(SIGN, LEFT);
    assert!(closed(&requests, &calendar));
    assert!(test.asked_for(&requests).is_none());
    test.open();
    test.session.end();
}

#[test]
fn no_tooltip_over_it_and_nothing_to_do_while_nothing_changes() {
    let mut test = Test::start(6);
    test.save(&bad(3, None));
    let surface = test.session.surface;
    let tooltip = |test: &mut Test| {
        test.session
            .pointer(0, &[1, surface, SIGN.0 << 8, SIGN.1 << 8]);
        test.session.frame();
        let requests = test.session.drain();
        let popup = (test.session.wm_base, 2);
        requests.iter().any(|r| (r.0, r.1) == popup)
    };
    assert!(tooltip(&mut test), "the sign has its tooltip");
    let window = test.open();
    assert!(!tooltip(&mut test), "a tooltip over the window");

    // A new minute wakes the bar for its clock.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let second = now.as_secs() % 60;
    if second >= 55 {
        std::thread::sleep(Duration::from_secs(61 - second));
    }
    test.session.drain();
    let before = threads_and_sleeps(test.session.bar.pid());
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(threads_and_sleeps(test.session.bar.pid()), before);
    assert_eq!(test.session.drain(), []);

    assert!(closed(&test.key(ESC), &window));
    test.session.pointer(1, &[1, surface]);
    // From elsewhere: the one that was up when the window opened is not brought back.
    test.session
        .pointer(0, &[1, surface, CLOCK.0 << 8, CLOCK.1 << 8]);
    test.session.frame();
    test.session.drain();
    test.session.pointer(1, &[1, surface]);
    test.session.drain();
    assert!(tooltip(&mut test), "the tooltip is back");
    test.session.end();
}

/// A second output, with a bar that is configured: its surface and layer surface.
fn second_output(test: &mut Test) -> (u32, u32) {
    let session = &mut test.session;
    let (compositor, layer_shell) = (session.compositor, session.layer_shell);
    global(
        &mut session.peer,
        common::session::REGISTRY,
        100,
        "wl_output",
        4,
    );
    let (mut output, mut surface, mut layer) = (0, 0, 0);
    loop {
        let (object, opcode, words) = session.read();
        if (object, opcode) == (common::session::REGISTRY, 0) && words[0] == 100 {
            output = words[words.len() - 1];
            session.describe(output, "TEST-2", "Test Monitor 2");
            let mode = [1, 800, 480, 60_000];
            event(&mut session.peer, output, 1, &mode);
            event(&mut session.peer, output, 2, &[]);
        } else if (object, opcode) == (compositor, 0) && output != 0 && surface == 0 {
            surface = words[0];
        } else if (object, opcode) == (layer_shell, 0) {
            layer = words[0];
        } else if surface != 0 && (object, opcode) == (surface, COMMIT) {
            break;
        }
    }
    event(&mut session.peer, layer, 0, &[3, SIZE, 480]);
    session.popup_surfaces.push(surface);
    session.drain();
    (surface, layer)
}

#[test]
fn it_opens_on_the_bar_whose_sign_was_clicked_and_goes_with_it() {
    let mut test = Test::start(6);
    test.save(&bad(30, None));
    let (surface, layer) = second_output(&mut test);
    let requests = test.click_on(surface, SIGN, LEFT);
    let window = test.asked_for(&requests).expect("no window");
    assert_eq!(window.of, layer);
    assert!(requests.contains(&(layer, KEYBOARD_INTERACTIVITY, vec![1])));
    // As much as that output has room for.
    assert!(
        window.size.0 <= 800 - SIZE && window.size.1 <= 480,
        "{:?}",
        window.size
    );
    test.place(&window);
    // The output goes.
    event(&mut test.session.peer, common::session::REGISTRY, 1, &[100]);
    assert!(closed(&test.session.drain(), &window), "the output");

    // The first bar's surface is closed under it.
    let window = test.open();
    assert!(window.size.1 > 480);
    let layer = test.session.layer_surface;
    event(&mut test.session.peer, layer, 1, &[]);
    assert!(closed(&test.session.drain(), &window), "the layer surface");
    test.session.end();
}
