//! specbar: a status bar for Wayland.
//!
//! Everything runs on one thread inside a single `zruntime::block_on`, which is also the runtime
//! that zbus uses. See `specs/001-project-skeleton/plan.md`.

pub mod clock;
pub mod config;
pub mod error;
pub mod event_loop;
pub mod layout;
pub mod paint;
pub mod pointer;
pub mod scene;
pub mod spawn;
pub mod style;
pub mod text;
pub mod timer;

use wayland_client::Connection;
use zruntime::SharedRuntime;
use zruntime::signal::{Signal, Signals};

pub use error::Error;

/// Runs the bar until SIGTERM or SIGINT, or until the Wayland connection fails.
pub fn run() -> Result<(), Error> {
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().map_err(Error::Setup)?;
        // Before connecting, so that a signal that arrives during startup is not lost.
        let mut signals =
            Signals::new(&runtime, [Signal::Terminate, Signal::Interrupt]).map_err(Error::Setup)?;
        let connection = Connection::connect_to_env().map_err(Error::Connect)?;

        let mut bar = std::pin::pin!(event_loop::run(&connection));
        let mut stop = std::pin::pin!(signals.recv());
        std::future::poll_fn(|cx| {
            if let std::task::Poll::Ready(signal) = stop.as_mut().poll(cx) {
                return std::task::Poll::Ready(signal.map(drop).map_err(Error::Setup));
            }
            bar.as_mut()
                .poll(cx)
                .map(|lost| lost.map(|never| match never {}))
        })
        .await
    })
}
