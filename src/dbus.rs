//! What the clients of D-Bus share: a call to the bus daemon, a connection that does not wait
//! for ever, and the wait before the next one. No Wayland or drawing.

use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use zbus::{Connection, Message, MessageStream, connection};
use zruntime::{Runtime, Shared};

pub const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";

/// The times of a client that reads again after a signal: the media players and the battery.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// How long a call may take.
    pub call: Duration,
    /// The delay before the first reconnect, which doubles up to `longest`.
    pub first: Duration,
    pub longest: Duration,
    /// A connection that worked for this long was good: the next delay is the first again.
    pub settled: Duration,
    /// The least time between two reads, so that a flood of signals costs little.
    pub reread: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            call: Duration::from_secs(5),
            first: Duration::from_millis(500),
            longest: Duration::from_secs(30),
            settled: Duration::from_secs(30),
            reread: Duration::from_millis(100),
        }
    }
}

pub fn failure(what: &str) -> zbus::Error {
    zbus::Error::Failure(what.to_owned())
}

/// A call to the bus daemon.
pub async fn bus<B>(connection: &Connection, method: &str, body: &B) -> zbus::Result<Message>
where
    B: serde::Serialize + zbus::wire::DynamicType,
{
    connection
        .call_method(Some(DBUS), DBUS_PATH, Some(DBUS), method, body)
        .await
}

/// A connection, whose calls and whose making may take `limit`.
pub async fn connect(
    runtime: &Runtime<Shared>,
    builder: connection::Builder<'_>,
    limit: Duration,
) -> zbus::Result<Connection> {
    let build = builder.method_timeout(limit).build();
    runtime
        .timeout(limit, build)
        .await
        .map_err(|_| failure("no answer"))?
}

/// The messages of `connection`, of which `queue` may wait while one is handled.
pub fn messages(connection: &Connection, queue: usize) -> MessageStream {
    let mut stream = MessageStream::from(connection);
    stream.set_max_queued(NonZeroUsize::new(queue).unwrap_or(NonZeroUsize::MIN));
    stream
}

/// The delays between reconnects, and whether the loss has been said.
pub struct Backoff {
    first: Duration,
    longest: Duration,
    settled: Duration,
    delay: Duration,
    said: bool,
}

impl Backoff {
    pub fn new(first: Duration, longest: Duration, settled: Duration) -> Self {
        Self {
            first,
            longest,
            settled,
            delay: first,
            said: false,
        }
    }

    /// The connection made at `since` is lost. Whether that is news: not again and again while
    /// none can be made.
    pub fn lost(&mut self, since: Instant) -> bool {
        if since.elapsed() >= self.settled {
            self.delay = self.first;
            self.said = false;
        }
        !std::mem::replace(&mut self.said, true)
    }

    /// Until the next try, which waits twice as long after that.
    pub async fn wait(&mut self, runtime: &Runtime<Shared>) {
        runtime.sleep(self.delay).await;
        self.delay = (self.delay * 2).min(self.longest);
    }
}
