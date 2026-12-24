//! Waits for the Wayland socket on the zruntime runtime of the current thread, together with
//! whatever else the application listens to.

use std::convert::Infallible;
use std::future::poll_fn;
use std::io;
use std::pin::pin;
use std::task::{Context, Poll};

use wayland_client::backend::WaylandError;
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle};
use zruntime::{Interest, SharedRuntime};

use crate::Error;

/// What is served by the loop. Wayland events are dispatched into it.
pub trait App: Dispatch<wl_registry::WlRegistry, ()> + Sized + 'static {
    /// Sends the first requests.
    fn start(&mut self, connection: &Connection, queue: &QueueHandle<Self>);

    /// Called after events: act on them, or fail.
    fn update(&mut self, queue: &QueueHandle<Self>) -> Result<(), Error>;

    /// Waits for events from other sources. Ready once one has been handled.
    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()>;
}

/// Serves the connection until it fails, so it only returns an error.
///
/// Must be awaited inside `zruntime::block_on`.
pub async fn run(connection: &Connection, app: &mut impl App) -> Result<Infallible, Error> {
    let runtime = SharedRuntime::current().map_err(Error::Setup)?;
    let mut queue = connection.new_event_queue();
    app.start(connection, &queue.handle());

    // A duplicate, so that the registration does not borrow from the connection.
    let socket = connection
        .backend()
        .poll_fd()
        .try_clone_to_owned()
        .map_err(Error::Setup)?;
    let socket = runtime.register(socket).map_err(Error::Setup)?;

    loop {
        queue
            .dispatch_pending(app)
            .map_err(|cause| lost(connection, cause))?;
        app.update(&queue.handle())?;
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
        poll_fn(|cx| {
            if let Poll::Ready(result) = readable.as_mut().poll(cx) {
                return Poll::Ready(result);
            }
            if flush_blocked && let Poll::Ready(result) = writable.as_mut().poll(cx) {
                return Poll::Ready(result);
            }
            app.poll(cx).map(|()| Ok(()))
        })
        .await
        .map_err(Error::Setup)?;

        // Whatever woke the loop: a timer that is already due when it is first polled would
        // otherwise keep the socket from ever being read. It does not block.
        match guard.read() {
            Ok(_) => {}
            Err(WaylandError::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(cause) => return Err(lost(connection, cause)),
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
