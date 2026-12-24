//! The connection to the IPC, on the loop and never blocking: subscribes to window and input
//! events as wanted, reads the tree when asked to and the keyboard's layouts once, switches the
//! layout, and reconnects with a growing delay when something goes wrong. There is no timer unless
//! a reply is awaited or a reconnect is due.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType};
use zruntime::{AsyncIo, Runtime, Shared, Sleep};

use super::protocol::{self, Decoder, Layouts, Tree};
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

/// What the bar uses the connection for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wants {
    /// Which window is on which workspace.
    pub windows: bool,
    /// The keyboard's layout.
    pub layouts: bool,
}

/// A switch of the keyboard layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
}

/// Where the subscription to the layouts stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    /// Not wanted, or the compositor has none.
    Off,
    Subscribing,
    /// [`PROBE`] is unanswered.
    Probing,
    /// `GET_INPUTS` is unanswered.
    Asking,
    Up,
}

/// A switch to a layout that no keyboard has: it changes nothing, and only a labwc that can switch
/// says that it worked. An earlier IPC of the fork takes the subscription and answers
/// `GET_INPUTS`, but sends no input events, so what it says would go stale.
const PROBE: &[u8] = b"input type:keyboard xkb_switch_layout 999";

#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    /// Something happened that needs no action: poll again.
    Nothing,
    /// [`Client::layouts`] says something else now.
    Layouts,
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
    /// To window events, or they are not wanted.
    subscribed: bool,
    input: Input,
    /// A command is unanswered.
    switching: bool,
    /// The stamp of the request in flight.
    asked: Option<Stamp>,
    deadline: Option<Pin<Box<Sleep<Shared>>>>,
    since: Instant,
    /// A tree has arrived.
    told: bool,
    /// Something has been answered.
    answered: bool,
}

impl Link {
    /// Whether some request is unanswered.
    fn waiting(&self) -> bool {
        !self.subscribed
            || self.asked.is_some()
            || self.switching
            || !matches!(self.input, Input::Off | Input::Up)
    }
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
    wants: Wants,
    /// A tree is to be read.
    want: bool,
    /// What the keyboard said last, on this connection.
    layouts: Option<Layouts>,
    /// A switch to ask for, once the one before has been answered.
    step: Option<Step>,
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
        let wants = Wants {
            windows: true,
            layouts: false,
        };
        Self::wanting(runtime, path, timing, loss, wants)
    }

    /// The same, for what `wants` says.
    pub fn wanting(
        runtime: &Runtime<Shared>,
        path: Option<PathBuf>,
        timing: Timing,
        loss: &'static str,
        wants: Wants,
    ) -> Self {
        let mut client = Self {
            loss,
            runtime: runtime.clone(),
            starting: path.is_some(),
            path,
            timing,
            state: State::Off,
            wants,
            want: false,
            layouts: None,
            step: None,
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

    /// Connected, or trying to be, to learn where windows are.
    pub fn windows(&self) -> bool {
        self.enabled() && self.wants.windows
    }

    /// The keyboard's layouts; `None` until the compositor has told, and without its support.
    pub fn layouts(&self) -> Option<&Layouts> {
        self.layouts.as_ref()
    }

    /// Switches the layout once the switch before has been answered; a step that still waits
    /// for that is replaced, so that a wheel cannot pile up commands.
    pub fn switch(&mut self, step: Step) {
        if matches!(&self.state, State::Connected(link) if link.input == Input::Up) {
            self.step = Some(step);
        }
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
                // Two subscriptions: a compositor without `input` refuses a list with it.
                let mut out = Vec::new();
                if self.wants.windows {
                    out = protocol::frame(protocol::SUBSCRIBE, br#"["window"]"#);
                }
                let mut input = Input::Off;
                if self.wants.layouts {
                    out.extend(protocol::frame(protocol::SUBSCRIBE, br#"["input"]"#));
                    input = Input::Subscribing;
                }
                self.state = State::Connected(Box::new(Link {
                    socket,
                    decoder: Decoder::default(),
                    out,
                    subscribed: !self.wants.windows,
                    input,
                    switching: false,
                    asked: None,
                    deadline: Some(Box::pin(self.runtime.sleep(self.timing.reply))),
                    since: Instant::now(),
                    told: false,
                    answered: false,
                }));
                self.want = self.wants.windows;
            }
            Err(e) => self.fail(&e.to_string()),
        }
    }

    /// Drops the connection and waits before the next. Says why only when it had been working, or
    /// was the first.
    fn fail(&mut self, why: &str) {
        let (told, settled) = match &self.state {
            State::Connected(link) => (link.answered, link.since.elapsed() >= self.timing.settled),
            _ => (false, false),
        };
        if told || self.starting {
            eprintln!("specbar: labwc IPC: {why}; {}", self.loss);
        }
        if told && settled {
            self.delay = self.timing.first;
        }
        self.starting = false;
        self.layouts = None;
        self.step = None;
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
                if let Some(step) = self.step.take_if(|_| !link.switching) {
                    let command: &[u8] = match step {
                        Step::Next => b"input type:keyboard xkb_switch_layout next",
                        Step::Previous => b"input type:keyboard xkb_switch_layout prev",
                    };
                    link.out
                        .extend(protocol::frame(protocol::RUN_COMMAND, command));
                    link.switching = true;
                    link.deadline = Some(Box::pin(self.runtime.sleep(self.timing.reply)));
                }
                if self.want && self.wants.windows && link.asked.is_none() {
                    self.want = false;
                    link.out.extend(protocol::frame(protocol::GET_TREE, b""));
                    link.asked = Some(stamp);
                    link.deadline = Some(Box::pin(self.runtime.sleep(self.timing.reply)));
                }
                let before = self.layouts.clone();
                let served = serve(link, cx, &mut self.want, &mut self.layouts, self.pid);
                match served {
                    Ok(Poll::Ready(mut update)) => {
                        // Without windows to wait for, any answer ends the start.
                        if matches!(update, Update::Tree(..))
                            || !self.wants.windows && link.answered
                        {
                            self.starting = false;
                        }
                        if update == Update::Nothing && before != self.layouts {
                            update = Update::Layouts;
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

fn no_layouts() {
    eprintln!("specbar: labwc IPC: no keyboard layouts from this labwc");
}

/// One round on a connection: at most one read, so that a flood cannot hold the loop.
fn serve(
    link: &mut Link,
    cx: &mut Context<'_>,
    want: &mut bool,
    layouts: &mut Option<Layouts>,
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
                    // Replies come in the order of the requests: windows first.
                    protocol::SUBSCRIBE if !link.subscribed => {
                        protocol::subscribed(payload).map_err(|e| e.to_string())?;
                        link.subscribed = true;
                    }
                    protocol::SUBSCRIBE if link.input == Input::Subscribing => {
                        link.answered = true;
                        match protocol::subscribed(payload) {
                            Ok(()) => {
                                link.input = Input::Probing;
                                link.out
                                    .extend(protocol::frame(protocol::RUN_COMMAND, PROBE));
                            }
                            Err(protocol::Error::Refused) => {
                                link.input = Input::Off;
                                no_layouts();
                            }
                            Err(e) => return Err(e.to_string()),
                        }
                    }
                    protocol::RUN_COMMAND if link.input == Input::Probing => {
                        if protocol::command_done(payload).map_err(|e| e.to_string())? {
                            link.input = Input::Asking;
                            link.out.extend(protocol::frame(protocol::GET_INPUTS, b""));
                        } else {
                            link.input = Input::Off;
                            no_layouts();
                        }
                    }
                    protocol::GET_INPUTS if link.input == Input::Asking => {
                        *layouts = protocol::inputs(payload).map_err(|e| e.to_string())?;
                        link.input = Input::Up;
                    }
                    protocol::EVENT_INPUT if matches!(link.input, Input::Asking | Input::Up) => {
                        if let Some(told) = protocol::input_event(payload) {
                            *layouts = Some(told);
                        }
                    }
                    protocol::RUN_COMMAND if link.switching => {
                        link.switching = false;
                        if !protocol::command_done(payload).map_err(|e| e.to_string())? {
                            eprintln!("specbar: labwc IPC: the layout was not switched");
                        }
                    }
                    protocol::GET_TREE if link.subscribed => {
                        if let Some(stamp) = link.asked.take() {
                            let tree = protocol::tree(payload, pid).map_err(|e| e.to_string())?;
                            link.told = true;
                            link.answered = true;
                            update = Update::Tree(tree, stamp);
                        }
                    }
                    // Whatever changed, the tree says how things are now.
                    protocol::EVENT_WINDOW => *want = true,
                    _ => {}
                }
            }
            if !link.waiting() {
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
