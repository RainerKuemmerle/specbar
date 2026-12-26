//! The application menu: the popup protocol, the pointer and the keyboard with its keymap played
//! by hand; the applications and the session's commands are stubs that write to files.

mod common;

use std::io::{IoSlice, Write};
use std::mem::MaybeUninit;
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::session::{LEFT, Popups, Session};
use common::{Fake, event};
use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags};

const KEYMAP: &str = r#"xkb_keymap {
xkb_keycodes { minimum = 8; maximum = 255;
  <ESC> = 9; <BKSP> = 22; <AD01> = 24; <RTRN> = 36; <AC01> = 38; <AC02> = 39; <AB01> = 52;
  <AB06> = 57; <AD03> = 26; <AD02> = 25; <AC09> = 46; <END> = 115; <DOWN> = 116; <RGHT> = 114; };
xkb_types {
  type "ONE_LEVEL" { modifiers = none; level_name[1] = "Any"; };
};
xkb_compatibility {
  interpret.repeat = True;
};
xkb_symbols {
  key <ESC> { [ Escape ] };
  key <BKSP> { [ BackSpace ] };
  key <RTRN> { [ Return ] };
  key <END> { [ End ] };
  key <DOWN> { [ Down ] };
  key <RGHT> { [ Right ] };
  key <AD01> { [ q ] };
  key <AC01> { [ a ] };
  key <AC02> { [ s ] };
  key <AD02> { [ w ] };
  key <AD03> { [ e ] };
  key <AC09> { [ l ] };
  key <AB01> { [ z ] };
  key <AB06> { [ n ] };
};
};"#;

// Linux's codes of the keys above.
const ESC: u32 = 1;
const BACKSPACE: u32 = 14;
const Q: u32 = 16;
const W: u32 = 17;
const E: u32 = 18;
const ENTER: u32 = 28;
const A: u32 = 30;
const L: u32 = 38;
const Z: u32 = 44;
const N: u32 = 49;
const END: u32 = 107;
const DOWN: u32 = 108;
const RIGHT_ARROW: u32 = 106;

/// `wl_seat.capabilities` of a pointer and a keyboard.
const POINTER_AND_KEYBOARD: u32 = 3;

struct Menu {
    session: Session,
    keyboard: u32,
    /// Where the applications are, and where the stubs write.
    apps: PathBuf,
    started: PathBuf,
}

struct Popup {
    id: u32,
    surface: u32,
    height: u32,
}

/// `wl_keyboard.keymap`, whose file goes beside the bytes.
fn keymap(session: &mut Session, keyboard: u32) {
    let file = rustix::fs::memfd_create("keymap", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
    let mut file = std::fs::File::from(file);
    file.write_all(KEYMAP.as_bytes()).unwrap();
    file.write_all(&[0]).unwrap();
    // The format is `xkb_v1`.
    let words = [keyboard, 16 << 16, 1, KEYMAP.len() as u32 + 1];
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_ne_bytes()).collect();
    let fds = [file.as_fd()];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut ancillary = SendAncillaryBuffer::new(&mut space);
    assert!(ancillary.push(SendAncillaryMessage::ScmRights(&fds)));
    let sent = rustix::net::sendmsg(
        &session.peer,
        &[IoSlice::new(&bytes)],
        &mut ancillary,
        SendFlags::empty(),
    );
    assert_eq!(sent.unwrap(), bytes.len());
}

fn stub(dir: &std::path::Path, id: &str, name: &str, categories: &str, started: &std::path::Path) {
    let text = format!(
        "[Desktop Entry]\nType=Application\nName={name}\nCategories={categories}\n\
         Exec=sh -c \"echo {id} >> {}\"\n",
        started.display()
    );
    std::fs::write(dir.join(format!("{id}.desktop")), text).unwrap();
}

impl Menu {
    /// A bar with the button, and stub applications.
    fn start(extra: &str) -> Self {
        let mut fake = Fake::new();
        let started = fake.file("started");
        let apps = fake.file("data/applications");
        std::fs::create_dir_all(&apps).unwrap();
        stub(&apps, "alpha", "Alpha", "Utility;", &started);
        stub(&apps, "zen", "Zen", "Network;", &started);
        let config = format!(
            "[panel]\nitems = [\"button:start\"]\n[button.start]\nglyph = \"g\"\n\
             menu = \"apps\"\n[app_menu]\nshutdown_command = \"echo off >> {}\"\n{extra}",
            started.display()
        );
        // Nothing of whoever runs the tests.
        for (name, dir) in [
            ("HOME", "home"),
            ("XDG_DATA_HOME", "none"),
            ("XDG_DATA_DIRS", "data"),
        ] {
            fake.set_env(name, fake.file(dir).to_str().unwrap().to_owned().as_str());
        }
        fake.set_env("PATH", "/usr/bin:/bin");
        let popups = Popups {
            config: &config,
            version: Some(6),
        };
        let session = Session::start_all(false, false, None, fake, popups);
        Self {
            session,
            keyboard: 0,
            apps,
            started,
        }
    }

    /// Reads until a popup is asked for, then places it at the size that was asked for.
    fn popup(&mut self) -> Popup {
        let session = &mut self.session;
        let (mut xdg, mut surface, mut size) = (None, 0, [0, 0]);
        loop {
            let request = session.read();
            if (request.0, request.1) == (session.wm_base, 2) {
                surface = request.2[1];
                session.popup_surfaces.push(surface);
                xdg = Some(request.2[0]);
            } else if request.1 == 1 && request.2.len() == 2 && xdg.is_some() {
                size = [request.2[0], request.2[1]];
            } else if Some(request.0) == xdg && request.1 == 2 {
                let (xdg, id) = (request.0, request.2[0]);
                event(&mut session.peer, id, 0, &[42, 0, size[0], size[1]]);
                event(&mut session.peer, xdg, 0, &[7]);
                return Popup {
                    id,
                    surface,
                    height: size[1],
                };
            }
        }
    }

    /// Clicks the button and, the first time, hands over the keyboard.
    fn open(&mut self) -> Popup {
        self.session.drain();
        self.session.over_y(18);
        self.session.button(LEFT, true);
        self.session.button(LEFT, false);
        // The tooltip comes first, without input: the menu is the popup that grabs.
        let menu = loop {
            let popup = self.popup();
            let grabbed = self
                .session
                .drain()
                .iter()
                .all(|r| (r.0, r.1) != (popup.id, 0));
            if grabbed {
                break popup;
            }
        };
        if self.keyboard == 0 {
            let seat = self.session.seat;
            event(&mut self.session.peer, seat, 0, &[POINTER_AND_KEYBOARD]);
            self.session.drain();
            self.keyboard = self.session.keyboard;
            keymap(&mut self.session, self.keyboard);
        }
        menu
    }

    fn key(&mut self, code: u32, pressed: bool) {
        let words = [9, 0, code, u32::from(pressed)];
        event(&mut self.session.peer, self.keyboard, 3, &words);
    }

    fn press(&mut self, codes: &[u32]) {
        for code in codes {
            self.key(*code, true);
            self.key(*code, false);
        }
    }

    fn closed(&mut self, popup: &Popup) -> bool {
        self.session
            .drain()
            .iter()
            .any(|r| (r.0, r.1) == (popup.id, 0))
    }

    /// What the stubs have written, once it has as many lines as `count`.
    fn started(&mut self, count: usize) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let text = std::fs::read_to_string(&self.started).unwrap_or_default();
            let lines: Vec<String> = text.lines().map(str::to_owned).collect();
            if lines.len() >= count && text.ends_with('\n') {
                return lines;
            }
            assert!(Instant::now() < deadline, "{lines:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn typing_searches_and_enter_starts() {
    let mut menu = Menu::start("");
    let popup = menu.open();
    // Enter with nothing marked does nothing.
    menu.press(&[ENTER]);
    assert!(!menu.closed(&popup));
    menu.press(&[Z, E, N, ENTER]);
    assert!(menu.closed(&popup));
    assert_eq!(menu.started(1), ["zen"]);
    // No match, so nothing to start.
    let popup = menu.open();
    menu.press(&[Q, Q, ENTER]);
    assert!(!menu.closed(&popup));
    // Escape empties the search, then closes.
    menu.press(&[ESC]);
    assert!(!menu.closed(&popup));
    menu.press(&[ESC]);
    assert!(menu.closed(&popup));
    menu.session.end();
}

#[test]
fn arrows_open_categories_and_run_the_session_commands() {
    let mut menu = Menu::start("");
    let popup = menu.open();
    // The first category, its first application.
    menu.press(&[DOWN, RIGHT_ARROW]);
    let submenu = menu.popup();
    menu.press(&[ESC]);
    assert!(menu.closed(&submenu) && !menu.closed(&popup));
    menu.press(&[ENTER]);
    menu.popup();
    menu.press(&[ENTER]);
    assert!(menu.closed(&popup));
    assert_eq!(menu.started(1), ["alpha"]);
    // The last entry is the only command of the session that is configured.
    menu.open();
    menu.press(&[END, ENTER]);
    assert_eq!(menu.started(2), ["alpha", "off"]);
    menu.session.end();
}

/// The application menu asks for the keyboard, keeps it for a submenu and gives it back with
/// its last popup.
#[test]
fn the_keyboard_is_given_back_with_the_last_popup() {
    let mut menu = Menu::start("");
    menu.open();
    let layer = menu.session.layer_surface;
    let asked = |requests: Vec<(u32, u16, Vec<u32>)>| -> Vec<u32> {
        let set = requests.into_iter().filter(|r| (r.0, r.1) == (layer, 4));
        set.map(|r| r.2[0]).collect()
    };
    menu.press(&[DOWN, RIGHT_ARROW]);
    menu.popup();
    assert_eq!(asked(menu.session.drain()), [0u32; 0], "a submenu");
    menu.press(&[ESC]);
    assert_eq!(asked(menu.session.drain()), [0u32; 0], "its end");
    menu.press(&[ESC]);
    assert_eq!(asked(menu.session.drain()), [0]);
    menu.session.end();
}

#[test]
fn a_held_key_repeats() {
    let mut menu = Menu::start("");
    let popup = menu.open();
    // 100 a second after 1 ms: faster than anything is drawn, and still the release is read.
    let keyboard = menu.keyboard;
    event(&mut menu.session.peer, keyboard, 5, &[100, 1]);
    menu.press(&[Q, Q, Q, Q, Q, Q]);
    menu.key(BACKSPACE, true);
    // Held until the menu has been left alone for a second, as nothing is left to delete: a
    // fixed time is too short for a bar on a busy machine.
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut quiet = 0;
    while quiet < 5 {
        let asked = menu.session.drain();
        let drawn = asked.iter().any(|r| (r.0, r.1) == (popup.surface, 6));
        quiet = if drawn { 0 } else { quiet + 1 };
        assert!(Instant::now() < deadline, "still drawing");
    }
    menu.key(BACKSPACE, false);
    // With one `q` left there would be no match.
    menu.press(&[A, L, ENTER]);
    assert_eq!(menu.started(1), ["alpha"]);
    menu.session.end();
}

#[test]
fn a_click_on_a_category_opens_it() {
    let mut menu = Menu::start("");
    let popup = menu.open();
    // The first row below the line that shows what was typed.
    let session = &mut menu.session;
    session.pointer(0, &[1, popup.surface, 40 << 8, 45 << 8]);
    session.frame();
    session.button(LEFT, true);
    session.button(LEFT, false);
    menu.popup();
    menu.session.end();
}

#[test]
fn an_installed_application_appears_in_the_open_menu() {
    let mut menu = Menu::start("");
    let popup = menu.open();
    menu.press(&[N, E, W]);
    menu.session.drain();
    stub(&menu.apps, "new", "New", "Utility;", &menu.started);
    // The menu is drawn again once the change has settled.
    menu.session.until(popup.surface, 6);
    menu.press(&[DOWN, ENTER]);
    assert_eq!(menu.started(1), ["new"]);
    menu.session.end();
}

#[test]
fn a_reload_closes_the_menu_and_the_next_click_opens_it() {
    let mut menu = Menu::start("");
    let popup = menu.open();
    let config = std::fs::read_to_string(menu.session.fake.file("config.toml")).unwrap();
    menu.session.save(&format!("{config}width = 300\n"));
    menu.session.until(popup.id, 0);
    menu.open();
    menu.session.end();
}

#[test]
fn a_long_category_stays_on_the_output_and_scrolls() {
    let mut menu = Menu::start("");
    for n in 0..100 {
        let id = format!("u{n:03}");
        stub(&menu.apps, &id, &id, "Utility;", &menu.started);
    }
    menu.open();
    // Accessories, the first category.
    menu.press(&[DOWN, RIGHT_ARROW]);
    let submenu = menu.popup();
    // The output is as high as the bar.
    assert!(submenu.height <= common::session::HEIGHT);
    // The last of them, far below what was shown.
    menu.press(&[END, ENTER]);
    assert_eq!(menu.started(1), ["u099"]);
    menu.session.end();
}
