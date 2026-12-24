//! The connection to the IPC, on the loop and never blocking: subscribes to window events, reads
//! the tree when asked to, and reconnects with a growing delay when something goes wrong. There
//! is no timer unless a reply is awaited or a reconnect is due.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType};
use zruntime::{AsyncIo, Runtime, Shared, Sleep};

use super::protocol::{self, Decoder, Tree};
use crate::placement::Stamp;

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// How long a reply may take.
    pub reply: Duration,
    /// The delay before the first reconnect, which doubles up to `longest`.
    pub first: Duration,
    pub longest: Duration,
    /// A connection that worked for this long was good: the next delay is the first again.
    pub settled: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            reply: Duration::from_secs(5),
            first: Duration::from_millis(100),
            longest: Duration::from_secs(30),
            settled: Duration::from_secs(30),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    /// Something happened that needs no action: poll again.
    Nothing,
    /// The reply to the request made at this stamp.
    Tree(Tree, Stamp),
    /// The connection failed; another is tried later.
    Lost,
}

struct Link {
    socket: AsyncIo<UnixStream, Shared>,
    decoder: Decoder,
    /// Not yet written.
    out: Vec<u8>,
    subscribed: bool,
    /// The stamp of the request in flight.
    asked: Option<Stamp>,
    deadline: Option<Pin<Box<Sleep<Shared>>>>,
    since: Instant,
    /// A tree has arrived.
    told: bool,
}

enum State {
    Off,
    Connected(Box<Link>),
    Waiting(Pin<Box<Sleep<Shared>>>),
}

pub struct Client {
    loss: &'static str,
    runtime: Runtime<Shared>,
    path: Option<PathBuf>,
    timing: Timing,
    state: State,
    /// A tree is to be read.
    want: bool,
    delay: Duration,
    /// The first connection has not yet answered or failed.
    starting: bool,
    /// This process, whose handles are looked for.
    pid: u32,
}

pub(crate) fn connect(path: &Path) -> io::Result<UnixStream> {
    let socket = rustix::net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::NONBLOCK | SocketFlags::CLOEXEC,
        None,
    )?;
    // On a Unix socket this succeeds or fails at once; a full backlog is a failure.
    rustix::net::connect(&socket, &SocketAddrUnix::new(path)?)?;
    Ok(UnixStream::from(socket))
}

impl Client {
    /// Connects to `path`; without one the client does nothing, ever.
    pub fn new(runtime: &Runtime<Shared>, path: Option<PathBuf>, timing: Timing) -> Self {
        Self::with_loss(runtime, path, timing, "showing one list of windows")
    }

    /// The same, `loss` saying what a lost connection means for the bar.
    pub fn with_loss(
        runtime: &Runtime<Shared>,
        path: Option<PathBuf>,
        timing: Timing,
        loss: &'static str,
    ) -> Self {
        let mut client = Self {
            loss,
            runtime: runtime.clone(),
            starting: path.is_some(),
            path,
            timing,
            state: State::Off,
            want: false,
            delay: timing.first,
            pid: std::process::id(),
        };
        client.open();
        client
    }

    pub fn enabled(&self) -> bool {
        self.path.is_some()
    }

    /// Still on the first connection, without an answer yet.
    pub fn starting(&self) -> bool {
        self.starting
    }

    /// Connected, and a tree has arrived.
    pub fn up(&self) -> bool {
        matches!(&self.state, State::Connected(link) if link.told)
    }

    /// Read the tree, once no other request is in flight.
    pub fn want_tree(&mut self) {
        self.want = true;
    }

    fn open(&mut self) {
        let Some(path) = &self.path else {
            return;
        };
        let socket = connect(path).and_then(|s| AsyncIo::new(&self.runtime, s));
        match socket {
            Ok(socket) => {
                self.state = State::Connected(Box::new(Link {
                    socket,
                    decoder: Decoder::default(),
                    out: protocol::frame(protocol::SUBSCRIBE, br#"["window"]"#),
                    subscribed: false,
                    asked: None,
                    deadline: Some(Box::pin(self.runtime.sleep(self.timing.reply))),
                    since: Instant::now(),
                    told: false,
                }));
                self.want = true;
            }
            Err(e) => self.fail(&e.to_string()),
        }
    }

    /// Drops the connection and waits before the next. Says why only when it had been working, or
    /// was the first.
    fn fail(&mut self, why: &str) {
        let (told, settled) = match &self.state {
            State::Connected(link) => (link.told, link.since.elapsed() >= self.timing.settled),
            _ => (false, false),
        };
        if told || self.starting {
            eprintln!("specbar: labwc IPC: {why}; {}", self.loss);
        }
        if told && settled {
            self.delay = self.timing.first;
        }
        self.starting = false;
        self.state = State::Waiting(Box::pin(self.runtime.sleep(self.delay)));
        self.delay = (self.delay * 2).min(self.timing.longest);
    }

    /// Writes, reads and keeps time. `stamp` is what is known now, for a request sent now.
    pub fn poll(&mut self, cx: &mut Context<'_>, stamp: Stamp) -> Poll<Update> {
        match &mut self.state {
            State::Off => Poll::Pending,
            State::Waiting(delay) => {
                if delay.as_mut().poll(cx).is_pending() {
                    return Poll::Pending;
                }
                self.open();
                Poll::Ready(Update::Nothing)
            }
            State::Connected(link) => {
                if self.want && link.asked.is_none() {
                    self.want = false;
                    link.out.extend(protocol::frame(protocol::GET_TREE, b""));
                    link.asked = Some(stamp);
                    link.deadline = Some(Box::pin(self.runtime.sleep(self.timing.reply)));
                }
                match serve(link, cx, &mut self.want, self.pid) {
                    Ok(Poll::Ready(update)) => {
                        if matches!(update, Update::Tree(..)) {
                            self.starting = false;
                        }
                        Poll::Ready(update)
                    }
                    Ok(Poll::Pending) => Poll::Pending,
                    Err(why) => {
                        self.fail(&why);
                        Poll::Ready(Update::Lost)
                    }
                }
            }
        }
    }
}

/// One round on a connection: at most one read, so that a flood cannot hold the loop.
fn serve(
    link: &mut Link,
    cx: &mut Context<'_>,
    want: &mut bool,
    pid: u32,
) -> Result<Poll<Update>, String> {
    while !link.out.is_empty() {
        let written = link
            .socket
            .poll_write_with(cx, |mut socket| socket.write(&link.out));
        match written {
            Poll::Ready(Ok(0)) => return Err("closed".to_owned()),
            Poll::Ready(Ok(count)) => {
                link.out.drain(..count);
            }
            Poll::Ready(Err(e)) => return Err(e.to_string()),
            Poll::Pending => break,
        }
    }

    let mut chunk = [0; 16 * 1024];
    let read = link
        .socket
        .poll_read_with(cx, |mut socket| socket.read(&mut chunk));
    let update = match read {
        Poll::Ready(Ok(0)) => return Err("closed".to_owned()),
        Poll::Ready(Ok(count)) => {
            link.decoder.push(&chunk[..count]);
            let mut update = Update::Nothing;
            while let Some((kind, payload)) = link.decoder.message().map_err(|e| e.to_string())? {
                match kind {
                    protocol::SUBSCRIBE if !link.subscribed => {
                        protocol::subscribed(payload).map_err(|e| e.to_string())?;
                        link.subscribed = true;
                    }
                    protocol::GET_TREE if link.subscribed => {
                        if let Some(stamp) = link.asked.take() {
                            let tree = protocol::tree(payload, pid).map_err(|e| e.to_string())?;
                            link.told = true;
                            update = Update::Tree(tree, stamp);
                        }
                    }
                    // Whatever changed, the tree says how things are now.
                    protocol::EVENT_WINDOW => *want = true,
                    _ => {}
                }
            }
            if link.subscribed && link.asked.is_none() {
                link.deadline = None;
            }
            Poll::Ready(update)
        }
        Poll::Ready(Err(e)) => return Err(e.to_string()),
        Poll::Pending => Poll::Pending,
    };

    // Also after a read: a peer that keeps sending events does not thereby answer.
    if let Some(deadline) = &mut link.deadline
        && deadline.as_mut().poll(cx).is_ready()
    {
        return Err("no reply".to_owned());
    }
    Ok(update)
}
