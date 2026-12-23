//! Waits for the Wayland socket on the zruntime runtime of the current thread.

use std::convert::Infallible;
use std::future::poll_fn;
use std::io;
use std::pin::pin;
use std::task::Poll;

use wayland_client::backend::WaylandError;
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle};
use zruntime::{Interest, SharedRuntime};

use crate::Error;

/// Serves the connection until it fails, so it only returns an error.
///
/// Must be awaited inside `zruntime::block_on`.
pub async fn run(connection: &Connection) -> Result<Infallible, Error> {
    let runtime = SharedRuntime::current().map_err(Error::Setup)?;
    let mut queue = connection.new_event_queue();
    let mut state = State;
    connection.display().get_registry(&queue.handle(), ());

    // A duplicate, so that the registration does not borrow from the connection.
    let socket = connection
        .backend()
        .poll_fd()
        .try_clone_to_owned()
        .map_err(Error::Setup)?;
    let socket = runtime.register(socket).map_err(Error::Setup)?;

    loop {
        queue
            .dispatch_pending(&mut state)
            .map_err(|cause| lost(connection, cause))?;
        let flush_blocked = match connection.flush() {
            Ok(()) => false,
            Err(WaylandError::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => true,
            Err(cause) => return Err(lost(connection, cause)),
        };
        // `None` means that events are already queued: dispatch them first.
        let Some(guard) = queue.prepare_read() else {
            continue;
        };

        let mut readable = pin!(socket.ready(Interest::Readable));
        let mut writable = pin!(socket.ready(Interest::Writable));
        let can_read = poll_fn(|cx| {
            if let Poll::Ready(result) = readable.as_mut().poll(cx) {
                return Poll::Ready(result.map(|()| true));
            }
            if flush_blocked && let Poll::Ready(result) = writable.as_mut().poll(cx) {
                return Poll::Ready(result.map(|()| false));
            }
            Poll::Pending
        })
        .await
        .map_err(Error::Setup)?;

        if can_read {
            match guard.read() {
                Ok(_) => {}
                Err(WaylandError::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(cause) => return Err(lost(connection, cause)),
            }
        }
    }
}

/// A protocol error from the compositor says more than the I/O error that follows it.
fn lost(connection: &Connection, cause: impl std::fmt::Display) -> Error {
    match connection.protocol_error() {
        Some(error) => Error::Lost(error.to_string()),
        None => Error::Lost(cause.to_string()),
    }
}

/// What events are dispatched into. Empty until there is something to draw.
struct State;

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
