//! Several small windows for the headless rig, driven by commands on standard input. Never run it
//! on a live session.
//!
//! ```text
//! toplevels [APPID[:TITLE]]...
//! ```
//!
//! Commands, one per line, where windows are numbered from 0 in the order of opening:
//!
//! ```text
//! open APPID [TITLE]    title N TEXT    appid N APPID
//! close N               parent N M      quit
//! child M APPID [TITLE] (a window that is a child of M from the start, as dialogs are)
//! ```
//!
//! It prints `N state [maximized] [activated]` when that changes, `N keyboard` and
//! `N keyboard gone` when a window gets and loses the keyboard, and `N close` when asked to
//! close, which it then does unless the application id starts with `stubborn`. It ends on `quit`
//! or after `TOPLEVELS_SECONDS` (120).
//!
//! Each window is a small one of a single colour. For pictures, `TOPLEVELS_SIZE=WxH` sets another
//! size and `TOPLEVELS_LOOK=page` draws lines as of a document, dark for every other window.

use std::fs::File;
use std::io::{BufRead, Write};
use std::os::fd::AsFd;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

const SIZE: (i32, i32) = (240, 160);

struct Window {
    app_id: String,
    surface: wl_surface::WlSurface,
    xdg: xdg_surface::XdgSurface,
    toplevel: xdg_toplevel::XdgToplevel,
    buffer: wl_buffer::WlBuffer,
    /// As in the last configure.
    states: String,
    reported: Option<String>,
    mapped: bool,
}

#[derive(Default)]
struct State {
    /// `None` once closed, so that the numbers stay.
    windows: Vec<Option<Window>>,
    /// The seat has one.
    keyboard: bool,
}

impl State {
    fn close(&mut self, n: usize) {
        if let Some(window) = self.windows.get_mut(n).and_then(Option::take) {
            window.toplevel.destroy();
            window.xdg.destroy();
            window.surface.destroy();
            window.buffer.destroy();
        }
    }
}

/// What the windows look like, from the environment.
#[derive(Clone, Copy)]
struct Look {
    width: i32,
    height: i32,
    page: bool,
}

impl Look {
    fn from_env() -> Self {
        let size = std::env::var("TOPLEVELS_SIZE").ok().and_then(|size| {
            let (width, height) = size.split_once('x')?;
            let side = |s: &str| s.parse().ok().filter(|s| (1..=4096).contains(s));
            Some((side(width)?, side(height)?))
        });
        let (width, height) = size.unwrap_or(SIZE);
        let page = std::env::var("TOPLEVELS_LOOK").is_ok_and(|look| look == "page");
        Self {
            width,
            height,
            page,
        }
    }

    fn colour(self, n: usize, x: i32, y: i32) -> u32 {
        const PLAIN: [u32; 6] = [0xa04040, 0x40a040, 0x4040a0, 0xa0a040, 0xa040a0, 0x40a0a0];
        if !self.page {
            return PLAIN[n % PLAIN.len()];
        }
        let (paper, ink, mark) = if n.is_multiple_of(2) {
            (0x1d2127, 0x6b7585, 0x8fbf7f)
        } else {
            (0xf4f4f2, 0xb4b7bc, 0x4a78b0)
        };
        // Lines of 8 pixels, 14 apart, of lengths that differ but are always the same.
        let (row, within) = ((y - 20) / 22, (y - 20) % 22);
        let length = (self.width - 48) * (40 + (row * 37 + n as i32 * 53) % 57) / 100;
        if y < 20 || within >= 8 || row % 6 == 5 || y > self.height - 20 {
            paper
        } else if (24..24 + length).contains(&x) {
            if row % 6 == 0 && x < 24 + length / 2 {
                mark
            } else {
                ink
            }
        } else {
            paper
        }
    }
}

/// The buffer of window `n`.
fn buffer(
    n: usize,
    look: Look,
    shm: &wl_shm::WlShm,
    handle: &QueueHandle<State>,
) -> Result<wl_buffer::WlBuffer, Box<dyn std::error::Error>> {
    let path = std::env::temp_dir().join(format!("toplevels-{}-{n}", std::process::id()));
    let mut file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    std::fs::remove_file(&path)?;
    let Look { width, height, .. } = look;
    let size = width * height * 4;
    let pixels: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| look.colour(n, x, y).to_le_bytes()))
        .flatten()
        .collect();
    file.write_all(&pixels)?;
    let pool = shm.create_pool(file.as_fd(), size, handle, ());
    let format = wl_shm::Format::Xrgb8888;
    let buffer = pool.create_buffer(0, width, height, width * 4, format, handle, ());
    pool.destroy();
    Ok(buffer)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let handle = queue.handle();
    let compositor: wl_compositor::WlCompositor = globals.bind(&handle, 1..=4, ())?;
    let shm: wl_shm::WlShm = globals.bind(&handle, 1..=1, ())?;
    let shell: xdg_wm_base::XdgWmBase = globals.bind(&handle, 1..=1, ())?;
    // Without a seat, or a keyboard, nothing is said of it.
    let _seat: Option<wl_seat::WlSeat> = globals.bind(&handle, 1..=5, ()).ok();

    let (send, commands) = mpsc::channel();
    for argument in std::env::args().skip(1) {
        let (app_id, title) = argument.split_once(':').unwrap_or((&argument, &argument));
        send.send(format!("open {app_id} {title}"))?;
    }
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                return;
            }
        }
    });

    let seconds = std::env::var("TOPLEVELS_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120);
    let look = Look::from_env();
    let start = Instant::now();
    let mut state = State::default();
    while start.elapsed() < Duration::from_secs(seconds) {
        // One command at a time, so that windows appear in order.
        if let Ok(line) = commands.try_recv() {
            let mut words = line.splitn(3, ' ');
            let command = words.next().unwrap_or_default();
            let first = words.next().unwrap_or_default();
            let rest = words.next().unwrap_or_default();
            let number: usize = first.parse().unwrap_or(usize::MAX);
            let window = state.windows.get(number).and_then(Option::as_ref);
            match (command, window) {
                ("open", _) | ("child", Some(_)) => {
                    let parent = (command == "child").then_some(number);
                    let (first, rest) = match parent {
                        Some(_) => rest.split_once(' ').unwrap_or((rest, "")),
                        None => (first, rest),
                    };
                    let n = state.windows.len();
                    let surface = compositor.create_surface(&handle, ());
                    let xdg = shell.get_xdg_surface(&surface, &handle, n);
                    let toplevel = xdg.get_toplevel(&handle, n);
                    toplevel.set_app_id(first.to_owned());
                    let title = if rest.is_empty() { first } else { rest };
                    toplevel.set_title(title.to_owned());
                    let parent = parent.and_then(|p| state.windows.get(p)?.as_ref());
                    toplevel.set_parent(parent.map(|p| &p.toplevel));
                    surface.commit();
                    state.windows.push(Some(Window {
                        app_id: first.to_owned(),
                        surface,
                        xdg,
                        toplevel,
                        buffer: buffer(n, look, &shm, &handle)?,
                        states: String::new(),
                        reported: None,
                        mapped: false,
                    }));
                }
                ("title", Some(window)) => window.toplevel.set_title(rest.to_owned()),
                ("appid", Some(window)) => window.toplevel.set_app_id(rest.to_owned()),
                ("parent", Some(window)) => {
                    let parent: usize = rest.parse().unwrap_or(usize::MAX);
                    let parent = state.windows.get(parent).and_then(Option::as_ref);
                    window.toplevel.set_parent(parent.map(|p| &p.toplevel));
                }
                ("close", Some(_)) => state.close(number),
                ("quit", _) => break,
                _ => eprintln!("toplevels: cannot {line:?}"),
            }
        }
        // A roundtrip also reads what the compositor has sent, such as pings.
        queue.roundtrip(&mut state)?;
        std::thread::sleep(Duration::from_millis(30));
    }
    Ok(())
}

impl State {
    fn window_of(&self, surface: &wl_surface::WlSurface) -> Option<usize> {
        self.windows
            .iter()
            .position(|w| w.as_ref().is_some_and(|w| w.surface == *surface))
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            let keyboard = capabilities.contains(wl_seat::Capability::Keyboard);
            if keyboard && !state.keyboard {
                seat.get_keyboard(handle, ());
            }
            state.keyboard = keyboard;
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { surface, .. } => {
                if let Some(n) = state.window_of(&surface) {
                    println!("{n} keyboard");
                }
            }
            wl_keyboard::Event::Leave { surface, .. } => {
                if let Some(n) = state.window_of(&surface) {
                    println!("{n} keyboard gone");
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, usize> for State {
    fn event(
        state: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        n: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let xdg_surface::Event::Configure { serial } = event else {
            return;
        };
        surface.ack_configure(serial);
        let Some(window) = state.windows.get_mut(*n).and_then(Option::as_mut) else {
            return;
        };
        if !window.mapped {
            window.mapped = true;
            window.surface.attach(Some(&window.buffer), 0, 0);
        }
        window.surface.commit();
        if window.reported.as_ref() != Some(&window.states) {
            println!("{n} state{}", window.states);
            window.reported = Some(window.states.clone());
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, usize> for State {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        n: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(window) = state.windows.get_mut(*n).and_then(Option::as_mut) else {
            return;
        };
        match event {
            xdg_toplevel::Event::Configure { states, .. } => {
                let has = |wanted: xdg_toplevel::State| {
                    let wanted = u32::from(wanted).to_ne_bytes();
                    states.as_chunks::<4>().0.contains(&wanted)
                };
                window.states.clear();
                if has(xdg_toplevel::State::Maximized) {
                    window.states.push_str(" maximized");
                }
                if has(xdg_toplevel::State::Activated) {
                    window.states.push_str(" activated");
                }
            }
            xdg_toplevel::Event::Close => {
                println!("{n} close");
                if !window.app_id.starts_with("stubborn") {
                    state.close(*n);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        shell: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_surface::WlSurface);
delegate_noop!(State: ignore wl_buffer::WlBuffer);
delegate_noop!(State: wl_shm_pool::WlShmPool);
delegate_noop!(State: wl_compositor::WlCompositor);
