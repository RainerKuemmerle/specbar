//! The panel of a script's item in a running bar: the popup asked of a compositor played by
//! hand, with a script that prints what the test appends to a file. The size the bar asks for is
//! checked against the layout the bar uses.

mod common;

use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::session::{LEFT, MIDDLE, Popups, RIGHT, Request, Session};
use common::{Fake, event};
use specbar::config::Config;
use specbar::paint::UNSCALED;
use specbar::script::Output;
use specbar::script::view::{self, Looks, View};
use specbar::text::Text;

/// `wl_seat.capabilities` of a pointer and a keyboard.
const POINTER_AND_KEYBOARD: u32 = 3;
const DESTROY: u16 = 0;
const COMMIT: u16 = 6;
const REPOSITION: u16 = 2;
const ESC: u32 = 1;
/// The thickness of the bars, and the output they are on.
const SIZE: u32 = 42;
const OUTPUT: (u32, u32) = (1280, 600);
/// On the item, along the bar and across it.
const AT: (u32, u32) = (5, 12);

/// What the script says: `rows` rows.
fn said(rows: usize) -> String {
    let rows: Vec<String> = (0..rows)
        .map(|i| format!(r#"["day {i}",{{"glyph":"*","text":"{i}"}}]"#))
        .collect();
    format!(
        r#"{{"text":"W","panel":{{"title":"Place","rows":[{}],"footer":"source"}}}}"#,
        rows.join(",")
    )
}

/// The panel that `line` describes, as the bar lays it out beside a bar of this length.
fn layout(line: &str, room: i32) -> View {
    let config = Config::parse("[script.a]\nexec = \"c\"").unwrap();
    let table = &config.scripts["a"];
    let looks = Looks {
        menu: &config.menu,
        states: &table.states,
        glyph_family: &table.glyph_font.family,
    };
    let panel = Output::of_line(line.as_bytes()).panel.expect("a panel");
    view::view(looks, &panel, room, UNSCALED, &mut Text::default())
}

fn words(size: (i32, i32)) -> (u32, u32) {
    (size.0 as u32, size.1 as u32)
}

/// A popup that grabs, as the bar asked for it.
struct Panel {
    surface: u32,
    xdg: u32,
    popup: u32,
    size: (u32, u32),
    anchor: [u32; 4],
    direction: (u32, u32),
}

struct Test {
    session: Session,
    keyboard: u32,
    output: PathBuf,
    ran: PathBuf,
    edge: &'static str,
}

impl Test {
    /// A bar on `edge` with the script `a`; `extra` follows its table.
    fn start(edge: &'static str, items: &str, extra: &str) -> Self {
        let mut fake = Fake::new();
        let output = fake.file("output");
        let ran = fake.file("ran");
        fake.set_env("PATH", "/usr/bin:/bin");
        std::fs::write(&output, "").unwrap();
        let config = format!(
            "[panel]\nposition = \"{edge}\"\nsize = {SIZE}\nitems = [{items}]\n\
             [script.a]\nexec = \"tail -n1 -f '{}'\"\n{}\n",
            output.display(),
            extra.replace("RAN", ran.to_str().unwrap()),
        );
        let popups = Popups {
            config: &config,
            version: Some(6),
        };
        let mut session = Session::start_all(false, false, None, fake, popups);
        // The current mode, and the thickness left to the bar.
        event(
            &mut session.peer,
            session.output,
            1,
            &[1, OUTPUT.0, OUTPUT.1, 60_000],
        );
        let horizontal = matches!(edge, "top" | "bottom");
        let (width, height) = if horizontal {
            (OUTPUT.0, 0)
        } else {
            (0, OUTPUT.1)
        };
        let layer = session.layer_surface;
        event(&mut session.peer, layer, 0, &[2, width, height]);
        let seat = session.seat;
        event(&mut session.peer, seat, 0, &[POINTER_AND_KEYBOARD]);
        session.drain();
        let keyboard = session.keyboard;
        Self {
            session,
            keyboard,
            output,
            ran,
            edge,
        }
    }

    fn left() -> Self {
        Self::start("left", "\"script:a\"", "")
    }

    fn room(&self) -> i32 {
        if matches!(self.edge, "top" | "bottom") {
            (OUTPUT.1 - SIZE) as i32
        } else {
            OUTPUT.1 as i32
        }
    }

    fn print(&self, line: &str) {
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&self.output)
            .unwrap();
        writeln!(file, "{line}").unwrap();
    }

    /// Prints `line` and reads until the bar has drawn something for it.
    fn says(&mut self, line: &str, surface: u32) -> Vec<Request> {
        self.print(line);
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut seen = Vec::new();
        while !seen
            .iter()
            .any(|r: &Request| (r.0, r.1) == (surface, COMMIT))
        {
            assert!(Instant::now() < deadline, "nothing drawn for {line}");
            seen.extend(self.session.drain());
        }
        seen.extend(self.session.drain());
        seen
    }

    /// The first output, which puts the item on the bar.
    fn says_first(&mut self, line: &str) {
        let surface = self.session.surface;
        self.says(line, surface);
    }

    fn click_at(&mut self, at: (u32, u32), button: u32) -> Vec<Request> {
        let surface = self.session.surface;
        // The item is at the start of the bar.
        let (x, y) = at;
        self.session.pointer(0, &[1, surface, x << 8, y << 8]);
        self.session.frame();
        self.session.button(button, true);
        self.session.button(button, false);
        self.session.drain()
    }

    fn click_item(&mut self) -> Vec<Request> {
        self.click_at(AT, LEFT)
    }

    /// The popup that grabs among `requests`, if any.
    fn asked_for(&self, requests: &[Request]) -> Option<Panel> {
        let find = |object: u32, opcode: u16| {
            requests
                .iter()
                .find(|r| (r.0, r.1) == (object, opcode))
                .map(|r| r.2.clone())
        };
        // A tooltip is a popup too: the panel is the one that grabs.
        let (xdg, get) = requests
            .iter()
            .filter(|r| (r.0, r.1) == (self.session.wm_base, 2))
            .filter_map(|r| Some((r.2.clone(), find(r.2[0], 2)?)))
            .find(|(_, get)| find(get[0], 1).is_some())?;
        let positioner = get[2];
        let word = |opcode| find(positioner, opcode);
        let (size, anchor) = (word(1)?, word(2)?);
        Some(Panel {
            surface: xdg[1],
            xdg: xdg[0],
            popup: get[0],
            size: (size[0], size[1]),
            anchor: [anchor[0], anchor[1], anchor[2], anchor[3]],
            direction: (word(3)?[0], word(4)?[0]),
        })
    }

    /// Places the popup as asked, and sees it drawn.
    fn place(&mut self, panel: &Panel) {
        self.session.popup_surfaces.push(panel.surface);
        let size = [0, 0, panel.size.0, panel.size.1];
        event(&mut self.session.peer, panel.popup, 0, &size);
        event(&mut self.session.peer, panel.xdg, 0, &[7]);
        let drawn = self.session.drain();
        assert!(
            drawn.iter().any(|r| (r.0, r.1) == (panel.surface, COMMIT)),
            "the panel is not drawn"
        );
    }

    /// Clicks the item, places the panel and moves the pointer onto it.
    fn open(&mut self) -> Panel {
        let requests = self.click_item();
        let panel = self.asked_for(&requests).expect("no panel");
        self.place(&panel);
        let surface = self.session.surface;
        self.session.pointer(1, &[1, surface]);
        panel
    }

    fn key(&mut self, key: u32) -> Vec<Request> {
        let keyboard = self.keyboard;
        for state in [1, 0] {
            event(&mut self.session.peer, keyboard, 3, &[9, 0, key, state]);
        }
        self.session.drain()
    }

    fn ran(&self) -> String {
        std::fs::read_to_string(&self.ran).unwrap_or_default()
    }
}

fn closed(requests: &[Request], panel: &Panel) -> bool {
    requests
        .iter()
        .any(|r| (r.0, r.1) == (panel.popup, DESTROY))
}

#[test]
fn a_click_opens_it_and_every_way_of_closing_works() {
    let mut test = Test::left();
    test.says_first(&said(3));

    // Escape.
    let panel = test.open();
    assert_eq!(panel.size, words(layout(&said(3), test.room()).size));
    assert!(closed(&test.key(ESC), &panel), "escape");
    // The compositor, for a click elsewhere.
    let panel = test.open();
    event(&mut test.session.peer, panel.popup, 1, &[]);
    let requests = test.session.drain();
    assert!(closed(&requests, &panel), "popup_done");
    // With it goes the keyboard, which opening asked for.
    let layer = test.session.layer_surface;
    assert!(requests.contains(&(layer, 4, vec![0])), "{requests:?}");
    // The item again: it closes, and the release does not open another.
    let panel = test.open();
    let requests = test.click_item();
    assert!(closed(&requests, &panel), "a click on the item");
    assert!(test.asked_for(&requests).is_none(), "opened again");
    // Another button, elsewhere on the bar.
    let panel = test.open();
    assert!(closed(&test.click_at((21, 500), RIGHT), &panel), "right");
    // A click inside does nothing: there is nothing to click.
    let panel = test.open();
    test.session
        .pointer(0, &[1, panel.surface, 20 << 8, 20 << 8]);
    test.session.frame();
    test.session.button(LEFT, true);
    test.session.button(LEFT, false);
    let requests = test.session.drain();
    assert!(!closed(&requests, &panel), "a click inside");
    assert!(test.asked_for(&requests).is_none());
    assert!(closed(&test.key(ESC), &panel));
    test.session.end();
}

#[test]
fn it_follows_the_output_and_goes_with_its_content() {
    let mut test = Test::left();
    test.says_first(&said(3));
    let mut panel = test.open();

    // Longer: moved to the new size and drawn again.
    let want = words(layout(&said(6), test.room()).size);
    assert!(want.1 > panel.size.1);
    let surface = test.session.surface;
    test.print(&said(6));
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut requests = Vec::new();
    let token = loop {
        assert!(Instant::now() < deadline, "not repositioned");
        requests.extend(test.session.drain());
        if let Some(r) = requests
            .iter()
            .find(|r| (r.0, r.1) == (panel.popup, REPOSITION))
        {
            let size = requests.iter().find(|q| (q.0, q.1) == (r.2[0], 1));
            assert_eq!(size.map(|s| (s.2[0], s.2[1])), Some(want));
            break r.2[1];
        }
    };
    panel.size = want;
    event(&mut test.session.peer, panel.popup, 2, &[token]);
    event(
        &mut test.session.peer,
        panel.popup,
        0,
        &[0, 0, want.0, want.1],
    );
    event(&mut test.session.peer, panel.xdg, 0, &[8]);
    let drawn = test.session.drain();
    assert!(drawn.iter().any(|r| (r.0, r.1) == (panel.surface, COMMIT)));
    assert!(!closed(&drawn, &panel));

    // The same again draws nothing, and new words of the same size draw without moving.
    test.print(&said(6));
    std::thread::sleep(Duration::from_millis(500));
    let quiet = test.session.drain();
    assert!(!quiet.iter().any(|r| (r.0, r.1) == (panel.surface, COMMIT)));
    let other = test.says(&said(6).replace("day", "Day"), panel.surface);
    assert!(
        !other
            .iter()
            .any(|r| (r.0, r.1) == (panel.popup, REPOSITION))
    );

    // No panel any more: closed, while the item stays.
    let requests = test.says(r#"{"text":"X"}"#, surface);
    assert!(closed(&requests, &panel), "content gone");
    let requests = test.click_item();
    assert!(test.asked_for(&requests).is_none(), "a panel of nothing");
    // It comes back with the content.
    test.says(r#"{"text":"Y","panel":{"title":"T"}}"#, surface);
    let panel = test.open();
    // And goes with the item.
    let requests = test.says(r#"{"panel":{"title":"T"}}"#, surface);
    assert!(closed(&requests, &panel), "item gone");
    test.session.end();
}

#[test]
fn a_command_of_its_own_wins_and_bad_content_is_no_panel() {
    let mut test = Test::start(
        "left",
        "\"script:a\"",
        "command = \"echo left >> 'RAN'\"\nmiddle_command = \"echo middle >> 'RAN'\"",
    );
    test.says_first(&said(3));
    let requests = test.click_item();
    assert!(test.asked_for(&requests).is_none(), "a command wins");
    let deadline = Instant::now() + Duration::from_secs(20);
    while test.ran() != "left\n" {
        assert!(Instant::now() < deadline, "not run: {:?}", test.ran());
        std::thread::sleep(Duration::from_millis(10));
    }
    test.session.end();

    let mut test = Test::start("left", "\"script:a\"", "middle_command = \"true\"");
    let surface = test.session.surface;
    for (i, bad) in ["7", "{}", r#"{"rows":"x"}"#, r#"{"version":9,"title":"T"}"#]
        .iter()
        .enumerate()
    {
        test.says(&format!(r#"{{"text":"{i}","panel":{bad}}}"#), surface);
        let requests = test.click_item();
        assert!(test.asked_for(&requests).is_none(), "{bad}");
    }
    // Far too long a line is passed over, and the item stays.
    test.print(&format!(
        r#"{{"text":"9","panel":{{"title":"{}"}}}}"#,
        "x".repeat(70_000)
    ));
    test.says(&said(2), surface);
    // Other buttons do not open it.
    for button in [MIDDLE, RIGHT] {
        let requests = test.click_at(AT, button);
        assert!(test.asked_for(&requests).is_none());
    }
    test.open();
    test.session.end();
}

#[test]
fn it_opens_away_from_every_edge_and_keeps_to_the_room() {
    // Of `xdg_positioner`: anchor and gravity.
    const EDGES: [(&str, (u32, u32)); 4] = [
        ("left", (7, 8)),
        ("right", (5, 6)),
        ("top", (6, 8)),
        ("bottom", (5, 7)),
    ];
    let long = said(32);
    for (edge, direction) in EDGES {
        let mut test = Test::start(edge, "\"script:a\"", "");
        test.says_first(&long);
        let panel = test.open();
        assert_eq!(panel.direction, direction, "{edge}");
        let [x, y, width, height] = panel.anchor;
        if matches!(edge, "top" | "bottom") {
            assert_eq!((y, height), (0, SIZE), "{edge}");
        } else {
            assert_eq!((x, width), (0, SIZE), "{edge}");
        }
        assert_eq!(panel.size, words(layout(&long, test.room()).size), "{edge}");
        assert!(panel.size.1 as i32 <= test.room(), "{edge}");
        assert!(closed(&test.key(ESC), &panel), "{edge}");
        test.session.end();
    }
}

#[test]
fn one_popup_at_a_time_and_a_reload_closes_it() {
    let mut test = Test::start("top", "\"script:a\", \"clock\"", "");
    test.says_first(&said(3));
    let panel = test.open();
    // A press on the bar ends it and opens nothing else.
    let requests = test.click_at((OUTPUT.0 - 20, 12), LEFT);
    assert!(closed(&requests, &panel));
    assert!(test.asked_for(&requests).is_none(), "the calendar too");
    // And the calendar's press does not leave a panel behind.
    let panel = test.open();
    let config = std::fs::read_to_string(test.session.fake.file("config.toml")).unwrap();
    test.session
        .save(&format!("{config}\n[menu]\npadding = [6, 6]\n"));
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut requests = Vec::new();
    while !closed(&requests, &panel) {
        assert!(Instant::now() < deadline, "not closed by the reload");
        requests.extend(test.session.drain());
    }
    // The script runs on, with its panel.
    test.open();
    test.session.end();
}
