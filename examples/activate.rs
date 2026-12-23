//! A window for the headless rig that activates itself with an `xdg-activation-v1` token, to see
//! that a token from the bar gets the focus. Never run it on a live session.
//!
//! ```text
//! activate TITLE [FILE]
//! ```
//!
//! Shows a window called TITLE. With FILE, it waits until that file exists and then activates the
//! window with the token in `XDG_ACTIVATION_TOKEN`. It ends when the window is closed, or after
//! 30 s.

use std::fs::File;
use std::io::Write;
use std::os::fd::AsFd;
use std::path::Path;
use std::time::{Duration, Instant};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

const SIDE: i32 = 200;

#[derive(Default)]
struct State {
    configured: bool,
    closed: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let title = args.next().ok_or("a title is missing")?;
    let trigger = args.next();

    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let handle = queue.handle();
    let compositor: wl_compositor::WlCompositor = globals.bind(&handle, 1..=4, ())?;
    let shm: wl_shm::WlShm = globals.bind(&handle, 1..=1, ())?;
    let shell: xdg_wm_base::XdgWmBase = globals.bind(&handle, 1..=1, ())?;

    let surface = compositor.create_surface(&handle, ());
    let toplevel = shell
        .get_xdg_surface(&surface, &handle, ())
        .get_toplevel(&handle, ());
    toplevel.set_title(title.clone());
    toplevel.set_app_id(title);
    surface.commit();
    let mut state = State::default();
    while !state.configured {
        queue.blocking_dispatch(&mut state)?;
    }

    let path = std::env::temp_dir().join(format!("activate-{}", std::process::id()));
    let mut file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    std::fs::remove_file(&path)?;
    let size = SIDE * SIDE * 4;
    file.write_all(&vec![0x80; size as usize])?;
    let pool = shm.create_pool(file.as_fd(), size, &handle, ());
    let buffer = pool.create_buffer(
        0,
        SIDE,
        SIDE,
        SIDE * 4,
        wl_shm::Format::Xrgb8888,
        &handle,
        (),
    );
    surface.attach(Some(&buffer), 0, 0);
    surface.commit();

    let start = Instant::now();
    let mut waiting = trigger.as_deref().map(Path::new);
    while !state.closed && start.elapsed() < Duration::from_secs(30) {
        if waiting.is_some_and(Path::exists) {
            waiting = None;
            let token = std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
            let activation: XdgActivationV1 = globals.bind(&handle, 1..=1, ())?;
            activation.activate(token, &surface);
        }
        // A roundtrip also reads what the compositor has sent, such as pings.
        queue.roundtrip(&mut state)?;
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            state.configured = true;
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Close = event {
            state.closed = true;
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
delegate_noop!(State: XdgActivationV1);
