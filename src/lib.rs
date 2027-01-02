//! specbar: a status bar for Wayland.
//!
//! Everything runs on one thread inside a single `zruntime::block_on`, which is also the runtime
//! that zbus uses. See `specs/001-project-skeleton/plan.md`.

pub mod appmenu;
pub mod apps;
pub mod asb;
pub mod battery;
pub mod brightness;
pub mod calendar;
pub mod check;
pub mod clipboard;
pub mod clock;
pub mod config;
pub mod corners;
mod dbus;
pub mod desktop;
pub mod error;
pub mod event_loop;
pub mod file;
pub mod i18n;
pub mod icons;
pub mod indicator;
pub mod info;
pub mod ipc;
pub mod keymap;
pub mod launcher;
pub mod layout;
pub mod locale;
pub mod media;
pub mod menu;
pub mod mistakes;
pub mod osd;
pub mod paint;
pub mod placement;
pub mod pointer;
pub mod scene;
pub mod script;
pub mod sizes;
pub mod spawn;
pub mod style;
pub mod supervise;
pub mod symbols;
pub mod text;
pub mod theme;
pub mod timer;
pub mod tooltip;
pub mod tray;
pub mod volume;
pub mod watch;
pub mod wayland;
pub mod windows;
pub mod workspaces;
pub mod xkb;

use std::cell::RefCell;
use std::future::poll_fn;
use std::path::PathBuf;
use std::pin::pin;
use std::rc::Rc;
use std::task::Poll;

use wayland_client::Connection;
use zruntime::SharedRuntime;
use zruntime::signal::{Signal, Signals};

pub use config::Config;
pub use error::Error;

/// Where `text` can be cut so that at most `max` bytes are left: between characters.
fn floor_boundary(text: &str, max: usize) -> usize {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    end
}

/// Runs the bar until SIGTERM or SIGINT, or until the Wayland connection fails. `explicit` is the
/// configuration file that was named, if one was; it or the default file is watched for changes.
pub fn run(config: Config, explicit: Option<PathBuf>) -> Result<(), Error> {
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().map_err(Error::Setup)?;
        // Before connecting, so that a signal that arrives during startup is not lost.
        let mut signals = Signals::new(
            &runtime,
            [Signal::Terminate, Signal::Interrupt, Signal::Child],
        )
        .map_err(Error::Setup)?;
        let connection = Connection::connect_to_env().map_err(Error::Connect)?;

        let children = Rc::new(RefCell::new(spawn::Children::default()));
        let mut app = wayland::App::new(&runtime, config, explicit, Rc::clone(&children))
            .map_err(Error::Setup)?;

        let mut bar = pin!(event_loop::run(&connection, &mut app));
        let mut stop = pin!(async {
            loop {
                match signals.recv().await {
                    Ok(Signal::Child) => children.borrow_mut().reap(),
                    other => return other,
                }
            }
        });
        poll_fn(|cx| {
            if let Poll::Ready(signal) = stop.as_mut().poll(cx) {
                return Poll::Ready(signal.map(drop).map_err(Error::Setup));
            }
            bar.as_mut()
                .poll(cx)
                .map(|lost| lost.map(|never| match never {}))
        })
        .await
    })
}
