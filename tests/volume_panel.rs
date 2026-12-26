//! The volume panel and the microphone in use: the popup asked of a compositor played by hand,
//! with a made-up sound server. Where a control is in the panel is found out from the same layout
//! the bar uses; that the bar asks for a popup of that size checks that the two agree.

mod common;
#[path = "common/pulse.rs"]
mod pulse;

use std::time::{Duration, Instant};

use common::session::{LEFT, Popups, RIGHT, Request, Session};
use common::{Fake, event};
use pulse::Server;
use specbar::config::Config;
use specbar::i18n::Words;
use specbar::layout::Mark;
use specbar::paint::UNSCALED;
use specbar::text::Text;
use specbar::volume::view::{self, Hit, Looks, Page, Section, View};
use specbar::volume::{Device, Kind, NORM, protocol};

/// `wl_seat.capabilities` of a pointer and a keyboard.
const POINTER_AND_KEYBOARD: u32 = 3;
const DESTROY: u16 = 0;
const COMMIT: u16 = 6;
const REPOSITION: u16 = 2;
const ESC: u32 = 1;
const ENTER: u32 = 28;
const HOME: u32 = 102;
const LEFTWARDS: u32 = 105;
const RIGHTWARDS: u32 = 106;
const DOWN: u32 = 108;
/// The height of the pointer over the volume, at the top of the bar.
const ICON: u32 = 12;
/// The indices that the fake server gives the devices, in the order of [`devices`].
const SPEAKERS: u32 = 1;
const HEADSET: u32 = 2;
const MIC: u32 = 3;
const WEBCAM: u32 = 4;

fn devices(server: &Server) {
    for line in [
        "sink speakers vol=50",
        "sink headset vol=30",
        "source mic vol=80",
        "source webcam vol=60",
        "default speakers",
        "input mic",
        "play 100 speakers",
    ] {
        server.command(line);
    }
}

fn listed(index: u32) -> Device {
    Device {
        index,
        name: index.to_string().into_bytes(),
        description: String::new(),
        volumes: vec![NORM / 2],
        muted: false,
        bluetooth: false,
        monitor: false,
    }
}

fn section(devices: &[Device]) -> Option<Section<'_>> {
    (!devices.is_empty()).then(|| Section {
        devices,
        default: devices.first(),
        mark: Mark::Glyph("x".to_owned()),
    })
}

/// The panel that lists these devices, the first of each being the default.
fn layout(outputs: &[u32], inputs: &[u32]) -> View {
    let config = Config::default();
    let words = Words::english();
    let looks = Looks {
        words: &words,
        menu: &config.menu,
        volume: &config.volume,
        microphone: &config.microphone_in_use,
    };
    let lists = [outputs, inputs].map(|l| l.iter().copied().map(listed).collect::<Vec<_>>());
    let page = Page {
        sections: [section(&lists[0]), section(&lists[1])],
        mixer: true,
        first: [0; 2],
        rows: 2,
        hover: None,
        focus: None,
    };
    view::view(looks, &page, UNSCALED, &mut Text::default())
}

fn middle(view: &View, hit: Hit) -> (u32, u32) {
    let (rect, _) = view.hits.iter().find(|h| h.1 == hit).expect("a control");
    let (x, y) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    (x as u32, y as u32)
}

/// A panel as the bar asked for it.
struct Panel {
    surface: u32,
    xdg: u32,
    popup: u32,
    size: (u32, u32),
}

struct Test {
    session: Session,
    server: Server,
    keyboard: u32,
    mixer: std::path::PathBuf,
}

impl Test {
    fn start(items: &str, extra: &str) -> Self {
        let mut fake = Fake::new();
        let socket = fake.file("pulse");
        let mixer = fake.file("mixer");
        fake.set_env("PULSE_SERVER", &format!("unix:{}", socket.display()));
        fake.set_env("PATH", "/usr/bin:/bin");
        // No keymap is sent: the panel knows the keys by their codes then.
        let server = Server::start(&socket);
        devices(&server);
        let config = format!(
            "[panel]\nitems = [{items}]\n[volume]\nmixer_command = 'echo mixer >> {}'\n{extra}",
            mixer.display()
        );
        let popups = Popups {
            config: &config,
            version: Some(6),
        };
        let mut session = Session::start_all(false, false, None, fake, popups);
        let seat = session.seat;
        event(&mut session.peer, seat, 0, &[POINTER_AND_KEYBOARD]);
        session.drain();
        let keyboard = session.keyboard;
        Self {
            session,
            server,
            keyboard,
            mixer,
        }
    }

    fn volume() -> Self {
        let mut test = Self::start("\"volume\"", "");
        // The volume is known once the bar shows it.
        test.wait("the volume", |t| t.server.subscribers() == 1);
        test.session.drain();
        test
    }

    /// Reads what the bar asks until `done`.
    fn wait(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "no {what}: {:?}",
                self.server.writes()
            );
            self.session.drain();
        }
    }

    fn written(&mut self, last: &str) {
        self.wait(last, |t| {
            t.server.writes().last().is_some_and(|w| w == last)
        });
    }

    fn click_icon(&mut self) -> Vec<Request> {
        self.session.over_y(ICON);
        self.session.button(LEFT, true);
        self.session.button(LEFT, false);
        self.session.drain()
    }

    /// The panel that `requests` ask for, if any.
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
        let size = find(get[2], 1)?;
        Some(Panel {
            surface: xdg[1],
            xdg: xdg[0],
            popup: get[0],
            size: (size[0], size[1]),
        })
    }

    /// Places the popup as asked, and answers what moves or resizes it, until it has the size of
    /// `view` and is drawn.
    fn settle(&mut self, panel: &mut Panel, view: &View) {
        let want = (view.size.0 as u32, view.size.1 as u32);
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut requests = self.session.drain();
        loop {
            let moved: Vec<Vec<u32>> = requests
                .iter()
                .filter(|r| (r.0, r.1) == (panel.popup, REPOSITION))
                .map(|r| r.2.clone())
                .collect();
            if let Some(last) = moved.last() {
                let size = requests
                    .iter()
                    .find(|r| (r.0, r.1) == (last[0], 1))
                    .expect("a size");
                panel.size = (size.2[0], size.2[1]);
                event(&mut self.session.peer, panel.popup, 2, &[last[1]]);
                let place = [0, 0, panel.size.0, panel.size.1];
                event(&mut self.session.peer, panel.popup, 0, &place);
                event(&mut self.session.peer, panel.xdg, 0, &[8]);
            } else if panel.size == want {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{:?} is not {want:?}",
                panel.size
            );
            requests = self.session.drain();
        }
    }

    /// Clicks the icon, and places and draws the panel with all devices.
    fn open(&mut self, view: &View) -> Panel {
        let requests = self.click_icon();
        let mut panel = self.asked_for(&requests).expect("no panel");
        self.session.popup_surfaces.push(panel.surface);
        let size = [0, 0, panel.size.0, panel.size.1];
        event(&mut self.session.peer, panel.popup, 0, &size);
        event(&mut self.session.peer, panel.xdg, 0, &[7]);
        self.settle(&mut panel, view);
        // The pointer goes over to it.
        self.session.pointer(1, &[1, self.session.surface]);
        panel
    }

    fn over(&mut self, panel: &Panel, (x, y): (u32, u32)) {
        self.session.pointer(0, &[1, panel.surface, x << 8, y << 8]);
        self.session.frame();
    }

    fn motion(&mut self, x: i32, y: i32) {
        self.session
            .pointer(2, &[0, (x * 256) as u32, (y * 256) as u32]);
        self.session.frame();
    }

    fn click(&mut self, panel: &Panel, at: (u32, u32)) {
        self.over(panel, at);
        self.session.button(LEFT, true);
        self.session.button(LEFT, false);
        self.session.drain();
    }

    fn wheel(&mut self, panel: &Panel, at: (u32, u32), notches: i32) {
        self.over(panel, at);
        self.session.pointer(9, &[0, (120 * notches) as u32]);
        self.session
            .pointer(4, &[0, 0, (15 * notches * 256) as u32]);
        self.session.frame();
        self.session.drain();
    }

    fn key(&mut self, key: u32) -> Vec<Request> {
        let keyboard = self.keyboard;
        for state in [1, 0] {
            event(&mut self.session.peer, keyboard, 3, &[9, 0, key, state]);
        }
        self.session.drain()
    }

    fn end(self) -> String {
        self.session.finish()
    }
}

fn closed(requests: &[Request], panel: &Panel) -> bool {
    requests
        .iter()
        .any(|r| (r.0, r.1) == (panel.popup, DESTROY))
}

fn full() -> View {
    layout(&[SPEAKERS, HEADSET], &[MIC, WEBCAM])
}

#[test]
fn a_click_opens_it_and_every_way_of_closing_ends_what_was_subscribed() {
    let mut test = Test::volume();
    let view = full();
    let quiet = protocol::MASK_SINK | protocol::MASK_SERVER;
    assert_eq!(test.server.masks(), [quiet]);
    assert_eq!(test.server.lists(), Vec::<u32>::new());

    // Escape.
    let panel = test.open(&view);
    assert_eq!(
        test.server.masks().last(),
        Some(&(quiet | protocol::MASK_SOURCE))
    );
    assert!(closed(&test.key(ESC), &panel), "escape");
    // The compositor, for a click elsewhere.
    let panel = test.open(&view);
    event(&mut test.session.peer, panel.popup, 1, &[]);
    let requests = test.session.drain();
    assert!(closed(&requests, &panel), "popup_done");
    // With it goes the keyboard, which opening asked for.
    let layer = test.session.layer_surface;
    assert!(requests.contains(&(layer, 4, vec![0])), "{requests:?}");
    // The icon again: it closes, and the release does not open another.
    let panel = test.open(&view);
    let requests = test.click_icon();
    assert!(closed(&requests, &panel), "a click on the icon");
    assert!(test.asked_for(&requests).is_none(), "opened again");
    // Another button too.
    let panel = test.open(&view);
    test.session.over_y(ICON);
    test.session.button(RIGHT, true);
    test.session.button(RIGHT, false);
    assert!(closed(&test.session.drain(), &panel), "a right click");

    // Closed, it asks for no more than before.
    test.wait("the quiet mask", |t| {
        t.server.masks().last() == Some(&quiet)
    });
    let asked = test.server.lists().len();
    test.server.command("sink headset vol=31");
    test.server.command("source mic vol=1");
    test.session.drain();
    assert_eq!(test.server.lists().len(), asked);
    assert_eq!(test.server.writes(), Vec::<String>::new());
    test.end();
}

#[test]
fn its_controls_change_the_server() {
    let mut test = Test::volume();
    let view = full();
    let panel = test.open(&view);
    let at = |hit| middle(&view, hit);

    test.click(&panel, at(Hit::Mute(Kind::Output, SPEAKERS)));
    test.written("mute speakers 1");
    test.click(&panel, at(Hit::Mute(Kind::Input, MIC)));
    test.written("mute mic 1");

    // Pressed on the slider, dragged far out of the panel, and let go there.
    let (_, track) = view.sliders[0].expect("a slider");
    let y = (track.y + track.height / 2) as u32;
    test.over(&panel, (track.x as u32 + 6, y));
    test.session.button(LEFT, true);
    test.written("volume speakers 0");
    test.motion(5000, -300);
    test.written("volume speakers 100");
    test.motion(-40, 2000);
    test.written("volume speakers 0");
    test.motion(track.x + track.width / 2, track.y);
    test.written("volume speakers 50");
    // Over the bar, whose coordinates the compositor then tells: the slider is still held.
    let bar = test.session.surface;
    test.session.pointer(1, &[1, panel.surface]);
    test.session.pointer(0, &[1, bar, 3 << 8, 500 << 8]);
    test.session.frame();
    test.written("volume speakers 0");
    // The popup was placed at 0, 0 of the bar.
    let x = track.x + track.width * 3 / 4;
    let (_, there) = view
        .value(Kind::Output, f64::from(x), 100)
        .expect("a value");
    test.motion(x, 700);
    test.written(&format!("volume speakers {there}"));
    test.session.pointer(1, &[1, bar]);
    test.session.pointer(0, &[1, panel.surface, 0, 0]);
    test.written("volume speakers 0");
    test.motion(track.x + track.width / 2, track.y);
    test.written("volume speakers 50");
    test.session.button(LEFT, false);
    test.session.drain();
    let writes = test.server.writes().len();
    test.motion(5000, y as i32);
    test.session.drain();
    assert_eq!(test.server.writes().len(), writes, "let go of");

    // The wheel over the row of the microphone's slider.
    test.wheel(&panel, at(Hit::Slider(Kind::Input, MIC)), -2);
    test.written("volume mic 90");

    // The keys: the output's slider at first, then down to the next control.
    test.key(LEFTWARDS);
    test.written("volume speakers 45");
    test.key(RIGHTWARDS);
    test.written("volume speakers 50");
    test.key(HOME);
    test.written("volume speakers 0");
    // Down: the first device, then the second, which Enter chooses.
    test.key(DOWN);
    test.key(DOWN);
    test.key(ENTER);
    test.written("move play 100 headset");
    assert!(test.server.writes().contains(&"default headset".to_owned()));

    // And the pointer chooses the microphone.
    test.click(&panel, at(Hit::Device(Kind::Input, WEBCAM)));
    test.written("default-input webcam");

    // The mixer entry runs the command and closes the panel.
    test.over(&panel, at(Hit::Mixer));
    test.session.button(LEFT, true);
    test.session.button(LEFT, false);
    assert!(closed(&test.session.drain(), &panel));
    let log = test.mixer.clone();
    test.wait("the mixer", |_| {
        std::fs::read_to_string(&log).unwrap_or_default() == "mixer\n"
    });
    let output = test.end();
    assert_eq!(output, "");
}

#[test]
fn a_device_that_goes_is_not_taken_for_another() {
    let mut test = Test::volume();
    test.server.command("sink usb vol=10");
    let view = layout(&[SPEAKERS, HEADSET, 5], &[MIC, WEBCAM]);
    let mut panel = test.open(&view);

    // Pressed on the headset, which goes before the button is let go: the next device is there
    // now, and is not chosen.
    test.over(&panel, middle(&view, Hit::Device(Kind::Output, HEADSET)));
    test.session.button(LEFT, true);
    test.session.drain();
    test.server.command("remove headset");
    let after = layout(&[SPEAKERS, 5], &[MIC, WEBCAM]);
    test.settle(&mut panel, &after);
    test.session.button(LEFT, false);
    test.session.drain();
    assert_eq!(test.server.writes(), Vec::<String>::new());

    // A slider held while the default moves on lets go.
    let (_, track) = after.sliders[0].expect("a slider");
    let y = track.y + track.height / 2;
    test.over(&panel, ((track.x + track.width * 3 / 4) as u32, y as u32));
    test.session.button(LEFT, true);
    test.wait("a volume", |t| !t.server.writes().is_empty());
    let writes = test.server.writes().len();
    test.server.command("default usb");
    test.server.command("remove speakers");
    let usb = layout(&[5], &[MIC, WEBCAM]);
    test.settle(&mut panel, &usb);
    test.motion(5000, y);
    test.session.button(LEFT, false);
    test.session.drain();
    assert_eq!(test.server.writes().len(), writes);

    // Without an output the icon and the panel go.
    test.server.command("remove usb");
    test.wait("the end", |t| {
        t.server.masks().last() == Some(&(protocol::MASK_SINK | protocol::MASK_SERVER))
    });
    assert_eq!(test.end(), "");
}

#[test]
fn a_server_that_goes_takes_the_panel_along() {
    let mut test = Test::volume();
    let view = full();
    let panel = test.open(&view);
    let (_, track) = view.sliders[0].expect("a slider");
    test.over(&panel, ((track.x + 30) as u32, (track.y + 5) as u32));
    test.session.button(LEFT, true);
    test.session.drain();
    test.server.command("stop");
    let mut seen = Vec::new();
    test.wait("the closing", |t| {
        seen.extend(t.session.drain());
        closed(&seen, &panel)
    });
    test.session.button(LEFT, false);
    assert!(test.end().contains("sound server"));
}

#[test]
fn a_command_of_an_older_configuration_runs_instead() {
    let mut test = Test::start("\"volume\"", "command = 'true'\n");
    test.wait("the volume", |t| t.server.subscribers() == 1);
    test.session.drain();
    let requests = test.click_icon();
    assert!(test.asked_for(&requests).is_none());
    test.end();
}

#[test]
fn the_microphone_in_use_appears_names_and_mutes() {
    let mut test = Test::start("\"microphone-in-use\"", "");
    let surface = test.session.surface;
    test.wait("the subscription", |t| t.server.subscribers() == 1);
    let mask = protocol::MASK_SOURCE | protocol::MASK_SOURCE_OUTPUT | protocol::MASK_SERVER;
    assert_eq!(test.server.masks(), [mask]);
    test.session.drain();
    // What records a monitor or shows a level is not the microphone in use: nothing is drawn.
    test.server.command("record 201 mic meter=1 app=Mixer");
    test.server.command("record 202 mic corked=1 app=Paused");
    assert_eq!(test.session.commits(), 0);

    test.server.command("record 200 mic app=Caller");
    test.session.until(surface, COMMIT);
    test.session.drain();
    test.session.over_y(ICON);
    test.session.button(LEFT, true);
    test.session.button(LEFT, false);
    test.written("mute mic 1");
    test.session.drain();
    test.session.button(LEFT, true);
    test.session.button(LEFT, false);
    test.written("mute mic 0");

    test.session.drain();
    test.server.command("end 200");
    test.session.until(surface, COMMIT);
    test.session.drain();
    // Nothing there to click any more.
    test.session.over_y(ICON);
    test.session.button(LEFT, true);
    test.session.button(LEFT, false);
    test.session.drain();
    assert_eq!(test.server.writes().len(), 2);
    assert_eq!(test.end(), "");
}
