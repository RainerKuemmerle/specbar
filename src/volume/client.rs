//! The connection to the sound server, on the loop and never blocking: it subscribes to changes,
//! reads the default sink when something changed, sends what the user asks for, and reconnects
//! with a growing delay. There is no timer unless a reply is awaited or a reconnect is due.

use std::io::{Read, Write as _};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use zruntime::{AsyncIo, Runtime, Shared, Sleep};

use super::protocol::{self, Decoder, Invalid, Message, Reader};
use super::{Sink, State, Write};

/// The length of PulseAudio's authentication cookie.
const COOKIE: usize = 256;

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

/// The server's socket, as libpulse finds it: the first local entry of `PULSE_SERVER`, or else
/// `pulse/native` in the runtime directory.
pub fn server_address(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = |name: &str| var(name).filter(|value| !value.is_empty());
    if let Some(servers) = set("PULSE_SERVER") {
        return servers.split_whitespace().find_map(|server| {
            // `{machine id}` restricts an entry to one machine.
            let server = match server.strip_prefix('{') {
                Some(rest) => rest.split_once('}')?.1,
                None => server,
            };
            let path = server.strip_prefix("unix:").unwrap_or(server);
            path.starts_with('/').then(|| PathBuf::from(path))
        });
    }
    let directory = set("PULSE_RUNTIME_PATH")
        .map(PathBuf::from)
        .or_else(|| set("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("pulse")))?;
    Some(directory.join("native"))
}

/// The cookie, or zeros: a server on the same machine knows the user by the socket.
fn cookie() -> Vec<u8> {
    let env = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let home = env("HOME").map(PathBuf::from);
    let config = env("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(home.as_ref()?.join(".config")));
    let files = match env("PULSE_COOKIE") {
        Some(file) => vec![Some(PathBuf::from(file))],
        None => vec![
            config.map(|dir| dir.join("pulse/cookie")),
            home.map(|dir| dir.join(".pulse-cookie")),
        ],
    };
    files
        .into_iter()
        .flatten()
        .find_map(|file| crate::file::read(&file, COOKIE as u64).ok())
        .filter(|cookie| cookie.len() == COOKIE)
        .unwrap_or_else(|| vec![0; COOKIE])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Request {
    Auth,
    Name,
    Subscribe,
    ServerInfo,
    SinkInfo,
}

struct Link {
    socket: AsyncIo<UnixStream, Shared>,
    decoder: Decoder,
    /// Not yet written.
    out: Vec<u8>,
    /// Of the last request.
    tag: u32,
    /// Sent and not answered; writes are counted by the state.
    awaited: Vec<(u32, Request)>,
    subscribed: bool,
    /// Something changed since the last query was sent.
    stale: bool,
    deadline: Option<Pin<Box<Sleep<Shared>>>>,
    since: Instant,
    /// The default sink, or that there is none, has been read.
    told: bool,
}

impl Link {
    fn send(&mut self, command: u32, build: impl FnOnce(&mut Message)) -> u32 {
        self.tag = self.tag.wrapping_add(1) % protocol::NONE;
        let mut message = Message::new(command, self.tag);
        build(&mut message);
        self.out.extend(message.frame());
        self.tag
    }

    fn request(&mut self, request: Request, command: u32, build: impl FnOnce(&mut Message)) {
        let tag = self.send(command, build);
        self.awaited.push((tag, request));
    }

    /// Queues what is due: a query after a change, and what the user asked for.
    fn queue(&mut self, state: &mut State) {
        if !self.subscribed {
            return;
        }
        if self.stale
            && !self
                .awaited
                .iter()
                .any(|a| matches!(a.1, Request::ServerInfo | Request::SinkInfo))
        {
            self.stale = false;
            self.request(Request::ServerInfo, protocol::GET_SERVER_INFO, |_| {});
        }
        let tag = self.tag.wrapping_add(1) % protocol::NONE;
        match state.write(tag) {
            Some(Write::Volume(sink, volumes)) => {
                self.send(protocol::SET_SINK_VOLUME, |m| {
                    m.u32(sink);
                    m.string(None);
                    m.volumes(&volumes);
                });
            }
            Some(Write::Mute(sink, mute)) => {
                self.send(protocol::SET_SINK_MUTE, |m| {
                    m.u32(sink);
                    m.string(None);
                    m.boolean(mute);
                });
            }
            None => {}
        }
    }

    /// One message of the server.
    fn take(&mut self, payload: &[u8], state: &mut State) -> Result<(), String> {
        let invalid = |e: Invalid| e.to_string();
        let (command, tag, mut rest) = protocol::head(payload).map_err(invalid)?;
        match command {
            protocol::SUBSCRIBE_EVENT => {
                let event = rest.u32().map_err(invalid)?;
                let index = rest.u32().map_err(invalid)?;
                let ours = state.shown().is_none_or(|sink| sink.index == index);
                // The server (7), or a sink (0): any that comes or goes, else ours.
                self.stale |= match (event & 0x0f, event & 0x30) {
                    (7, _) => true,
                    (0, 0x10) => ours,
                    (0, _) => true,
                    _ => false,
                };
            }
            protocol::REPLY | protocol::ERROR => {
                let error = command == protocol::ERROR;
                // Only an answer to a request moves the deadline.
                if state.answered(tag) {
                    self.deadline = None;
                    // Refused: what was asked is not so.
                    if error {
                        state.forget();
                    }
                    self.stale = true;
                } else if let Some(at) = self.awaited.iter().position(|a| a.0 == tag) {
                    let (_, request) = self.awaited.remove(at);
                    self.deadline = None;
                    self.answer(request, tag, (!error).then_some(rest), state)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The reply to `request`; `None` for an error.
    fn answer(
        &mut self,
        request: Request,
        tag: u32,
        reply: Option<Reader<'_>>,
        state: &mut State,
    ) -> Result<(), String> {
        let invalid = |e: Invalid| e.to_string();
        match (request, reply) {
            (Request::Auth, Some(mut reply)) => {
                let version = reply.u32().map_err(invalid)? & 0xffff;
                if version < protocol::OLDEST {
                    return Err(format!("protocol version {version} is too old"));
                }
                self.request(Request::Name, protocol::SET_CLIENT_NAME, |m| {
                    m.properties(&[("application.name", "specbar")]);
                });
            }
            (Request::Name, Some(_)) => {
                self.request(Request::Subscribe, protocol::SUBSCRIBE, |m| {
                    m.u32(protocol::SUBSCRIPTION);
                });
                self.subscribed = true;
                self.stale = true;
            }
            (Request::Subscribe, Some(_)) => {}
            (Request::Auth | Request::Name | Request::Subscribe, None) => {
                return Err("the server refused the connection".to_owned());
            }
            (Request::ServerInfo, Some(reply)) => {
                match protocol::default_sink(reply).map_err(invalid)? {
                    Some(name) => {
                        self.request(Request::SinkInfo, protocol::GET_SINK_INFO, |m| {
                            m.u32(protocol::NONE);
                            m.string(Some(&name));
                        });
                    }
                    None => self.read(None, tag, state),
                }
            }
            (Request::SinkInfo, Some(reply)) => {
                let sink = protocol::sink(reply).map_err(invalid)?;
                self.read(Some(sink), tag, state);
            }
            // No such sink, or no information.
            (Request::ServerInfo | Request::SinkInfo, None) => self.read(None, tag, state),
        }
        Ok(())
    }

    fn read(&mut self, sink: Option<Sink>, tag: u32, state: &mut State) {
        state.read(sink, tag);
        self.told = true;
    }

    /// Writes what is queued, as far as the socket takes it.
    fn flush(&mut self, cx: &mut Context<'_>) -> Result<(), String> {
        while !self.out.is_empty() {
            let written = self
                .socket
                .poll_write_with(cx, |mut socket| socket.write(&self.out));
            match written {
                Poll::Ready(Ok(0)) => return Err("closed".to_owned()),
                Poll::Ready(Ok(count)) => {
                    self.out.drain(..count);
                }
                Poll::Ready(Err(e)) => return Err(e.to_string()),
                Poll::Pending => break,
            }
        }
        Ok(())
    }

    /// One round: at most one read, so that a flood cannot hold the loop. Ready after a read.
    fn serve(&mut self, cx: &mut Context<'_>, state: &mut State) -> Result<Poll<()>, String> {
        self.queue(state);
        self.flush(cx)?;
        let mut chunk = [0; 16 * 1024];
        let read = self
            .socket
            .poll_read_with(cx, |mut socket| socket.read(&mut chunk));
        let progress = match read {
            Poll::Ready(Ok(0)) => return Err("closed".to_owned()),
            Poll::Ready(Ok(count)) => {
                self.decoder.push(&chunk[..count]);
                while let Some(payload) = self.decoder.message().map_err(|e| e.to_string())? {
                    let payload = payload.to_vec();
                    self.take(&payload, state)?;
                }
                self.queue(state);
                self.flush(cx)?;
                Poll::Ready(())
            }
            Poll::Ready(Err(e)) => return Err(e.to_string()),
            Poll::Pending => Poll::Pending,
        };
        Ok(progress)
    }
}

enum Connection {
    Off,
    Connected(Box<Link>),
    Waiting(Pin<Box<Sleep<Shared>>>),
}

pub struct Client {
    runtime: Option<Runtime<Shared>>,
    path: Option<PathBuf>,
    timing: Timing,
    connection: Connection,
    state: State,
    changed: bool,
    delay: Duration,
    /// The first connection has not yet failed.
    starting: bool,
}

impl Client {
    /// A client that never connects.
    pub fn off() -> Self {
        Self {
            runtime: None,
            path: None,
            timing: Timing::default(),
            connection: Connection::Off,
            state: State::default(),
            changed: false,
            delay: Duration::ZERO,
            starting: false,
        }
    }

    /// Connects to `path`; without one the client does nothing, ever.
    pub fn new(runtime: &Runtime<Shared>, path: Option<PathBuf>, timing: Timing) -> Self {
        let mut client = Self {
            runtime: Some(runtime.clone()),
            path,
            timing,
            delay: timing.first,
            starting: true,
            ..Self::off()
        };
        client.open();
        client
    }

    /// The default sink, as it is to be shown; `None` without one or without a server.
    pub fn sink(&self) -> Option<Sink> {
        self.state.shown()
    }

    /// Whether [`Self::sink`] may have changed since the last call.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Notches of the wheel, negative for up. Sent by the next [`Self::poll`].
    pub fn scroll(&mut self, notches: i32, step: u32, max: u32) {
        self.state.scroll(notches, step, max);
        self.changed = true;
    }

    pub fn toggle_mute(&mut self) {
        self.state.toggle_mute();
        self.changed = true;
    }

    fn open(&mut self) {
        let (Some(runtime), Some(path)) = (&self.runtime, &self.path) else {
            return;
        };
        let socket = crate::ipc::client::connect(path).and_then(|s| AsyncIo::new(runtime, s));
        match socket {
            Ok(socket) => {
                let mut link = Link {
                    socket,
                    decoder: Decoder::default(),
                    out: Vec::new(),
                    tag: 0,
                    awaited: Vec::new(),
                    subscribed: false,
                    stale: false,
                    deadline: None,
                    since: Instant::now(),
                    told: false,
                };
                let cookie = cookie();
                link.request(Request::Auth, protocol::AUTH, |m| {
                    m.u32(protocol::VERSION);
                    m.arbitrary(&cookie);
                });
                self.connection = Connection::Connected(Box::new(link));
            }
            Err(e) => self.fail(&e),
        }
    }

    /// Drops the connection and waits before the next. Says why only when it had been working, or
    /// was the first.
    fn fail(&mut self, why: &dyn std::fmt::Display) {
        let (told, settled) = match &self.connection {
            Connection::Connected(link) => (link.told, link.since.elapsed() >= self.timing.settled),
            _ => (false, false),
        };
        if told || self.starting {
            eprintln!("specbar: sound server: {why}; no volume until it is back");
        }
        if told && settled {
            self.delay = self.timing.first;
        }
        self.starting = false;
        self.state = State::default();
        self.changed = true;
        let Some(runtime) = &self.runtime else {
            return;
        };
        self.connection = Connection::Waiting(Box::pin(runtime.sleep(self.delay)));
        self.delay = (self.delay * 2).min(self.timing.longest);
    }

    /// Writes, reads and keeps time. Ready once something has happened.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        match &mut self.connection {
            Connection::Off => Poll::Pending,
            Connection::Waiting(delay) => {
                std::task::ready!(delay.as_mut().poll(cx));
                self.open();
                Poll::Ready(())
            }
            Connection::Connected(link) => {
                let mut result = link.serve(cx, &mut self.state);
                if result == Ok(Poll::Ready(())) {
                    self.changed = true;
                }
                // Also after a read: a peer that keeps sending events does not thereby answer.
                let waiting = !link.awaited.is_empty() || self.state.writing();
                if !waiting {
                    link.deadline = None;
                } else if let Some(runtime) = &self.runtime {
                    let deadline = link
                        .deadline
                        .get_or_insert_with(|| Box::pin(runtime.sleep(self.timing.reply)));
                    if result.is_ok() && deadline.as_mut().poll(cx).is_ready() {
                        result = Err("no reply".to_owned());
                    }
                }
                match result {
                    Ok(progress) => progress,
                    Err(why) => {
                        self.fail(&why);
                        Poll::Ready(())
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_is_found_as_libpulse_does() {
        let at = |vars: &[(&str, &str)]| {
            server_address(|name| {
                let found = vars.iter().find(|v| v.0 == name);
                found.map(|v| v.1.to_owned())
            })
        };
        let path = |p: &str| Some(PathBuf::from(p));
        assert_eq!(at(&[("XDG_RUNTIME_DIR", "/r")]), path("/r/pulse/native"));
        assert_eq!(
            at(&[("XDG_RUNTIME_DIR", "/r"), ("PULSE_RUNTIME_PATH", "/p")]),
            path("/p/native")
        );
        for server in ["unix:/s", "/s", "{abc}unix:/s", "tcp:host:1 unix:/s"] {
            assert_eq!(at(&[("PULSE_SERVER", server)]), path("/s"), "{server}");
        }
        // Named, but not local: the default one is not used instead.
        for server in ["tcp:host", "host", "{abc"] {
            let vars = [("PULSE_SERVER", server), ("XDG_RUNTIME_DIR", "/r")];
            assert_eq!(at(&vars), None, "{server}");
        }
        assert_eq!(at(&[]), None);
    }
}
