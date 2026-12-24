//! A made-up sound server on a socket of one's own, which can be told what to say, also
//! nonsense. It speaks as much of PulseAudio's protocol as the bar uses. It is driven by lines:
//!
//! ```text
//! sink NAME KEY=VALUE ...  add or change an output: vol=40 or vol=40,20 (percent per channel),
//!                          mute=0|1, desc=TEXT (to the end of the line), bt=0|1
//! remove NAME
//! default NAME             NAME "none" for no default
//! hang on | hang off       stop answering
//! hold on | hold off       keep back the replies to writes, then send them
//! refuse on | refuse off   answer writes with an error
//! garbage | huge | cut     send nonsense, an absurd frame, half a frame
//! unknown                  send messages and events that the bar does not know
//! drop                     close all connections
//! stop | start             remove the socket, and listen again
//! ```
#![allow(dead_code)] // each user takes its own part

use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use specbar::volume::protocol::{self, Decoder, Message, Reader};
use specbar::volume::{NORM, Sink, percent, scaled};

/// `invalid request` of PulseAudio's error codes, and `no such entity`.
const INVALID: u32 = 3;
const NO_ENTITY: u32 = 5;

#[derive(Default)]
struct State {
    sinks: Vec<Sink>,
    default: Option<String>,
    next: u32,
    /// Connections that are open, and whether each has subscribed.
    peers: Vec<(u64, UnixStream, bool)>,
    accepted: u64,
    /// Every request that changes something, such as `volume NAME 40,20` or `mute NAME 1`.
    writes: Vec<String>,
    hang: bool,
    hold: bool,
    refuse: bool,
    held: Vec<(u64, Vec<u8>)>,
    listening: bool,
}

pub struct Server {
    path: PathBuf,
    state: Arc<Mutex<State>>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

impl Server {
    pub fn start(path: &Path) -> Self {
        let server = Self {
            path: path.to_owned(),
            state: Arc::default(),
        };
        server.listen();
        server
    }

    fn listen(&self) {
        let _ = std::fs::remove_file(&self.path);
        let listener = UnixListener::bind(&self.path).unwrap();
        listener.set_nonblocking(true).unwrap();
        lock(&self.state).listening = true;
        let state = Arc::clone(&self.state);
        std::thread::spawn(move || {
            while lock(&state).listening {
                match listener.accept() {
                    Ok((peer, _)) => {
                        peer.set_nonblocking(false).unwrap();
                        let id = {
                            let mut state = lock(&state);
                            state.accepted += 1;
                            let id = state.accepted;
                            state.peers.push((id, peer.try_clone().unwrap(), false));
                            id
                        };
                        let state = Arc::clone(&state);
                        std::thread::spawn(move || serve(&state, id, peer));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(2)),
                }
            }
        });
    }

    /// How many connections have been accepted.
    pub fn accepted(&self) -> u64 {
        lock(&self.state).accepted
    }

    /// How many clients have subscribed and are still there.
    pub fn subscribers(&self) -> usize {
        lock(&self.state).peers.iter().filter(|p| p.2).count()
    }

    pub fn writes(&self) -> Vec<String> {
        lock(&self.state).writes.clone()
    }

    /// The writes, once there are `count` of them.
    pub fn wait_writes(&self, count: usize) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.writes().len() < count {
            assert!(Instant::now() < deadline, "only {:?}", self.writes());
            std::thread::sleep(Duration::from_millis(5));
        }
        self.writes()
    }

    /// Obeys a line of the list above.
    pub fn command(&self, line: &str) {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let on = rest == "on";
        match word {
            "stop" => {
                lock(&self.state).listening = false;
                let _ = std::fs::remove_file(&self.path);
                self.command("drop");
            }
            "start" => self.listen(),
            _ => {}
        }
        let mut state = lock(&self.state);
        match word {
            "sink" => sink(&mut state, rest),
            "remove" => {
                if let Some(at) = state.sinks.iter().position(|s| s.name == rest.as_bytes()) {
                    let index = state.sinks.remove(at).index;
                    event(&mut state, 0x20, index);
                }
            }
            "default" => {
                state.default = (rest != "none").then(|| rest.to_owned());
                event(&mut state, 0x17, protocol::NONE);
            }
            "hang" => state.hang = on,
            "refuse" => state.refuse = on,
            "hold" => {
                state.hold = on;
                if !on {
                    for (id, frame) in std::mem::take(&mut state.held) {
                        send(&mut state, id, &frame);
                    }
                }
            }
            "garbage" => everyone(&mut state, &[0x5a; 64]),
            "huge" => {
                let mut frame = Message::new(protocol::REPLY, 1).frame();
                frame[..4].copy_from_slice(&u32::MAX.to_be_bytes());
                everyone(&mut state, &frame);
            }
            "cut" => {
                let frame = Message::new(protocol::REPLY, 1).frame();
                everyone(&mut state, &frame[..frame.len() - 3]);
                drop_all(&mut state);
            }
            "unknown" => {
                let mut message = Message::new(250, protocol::NONE);
                message.string(Some(b"news"));
                everyone(&mut state, &message.frame());
                event(&mut state, 0x39, 4);
                everyone(&mut state, &Message::new(protocol::REPLY, 0xdead).frame());
            }
            "drop" => drop_all(&mut state),
            _ => {}
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.command("stop");
    }
}

fn drop_all(state: &mut State) {
    for (_, peer, _) in state.peers.drain(..) {
        let _ = peer.shutdown(Shutdown::Both);
    }
}

fn everyone(state: &mut State, bytes: &[u8]) {
    for (_, peer, _) in &mut state.peers {
        let _ = peer.write_all(bytes);
    }
}

fn send(state: &mut State, id: u64, frame: &[u8]) {
    if let Some((_, peer, _)) = state.peers.iter_mut().find(|p| p.0 == id) {
        let _ = peer.write_all(frame);
    }
}

fn event(state: &mut State, kind: u32, index: u32) {
    let mut message = Message::new(protocol::SUBSCRIBE_EVENT, protocol::NONE);
    message.u32(kind);
    message.u32(index);
    let frame = message.frame();
    for (_, peer, subscribed) in &mut state.peers {
        if *subscribed {
            let _ = peer.write_all(&frame);
        }
    }
}

fn sink(state: &mut State, words: &str) {
    let (words, description) = match words.split_once("desc=") {
        Some((words, description)) => (words, Some(description)),
        None => (words, None),
    };
    let mut words = words.split_whitespace();
    let Some(name) = words.next() else {
        return;
    };
    let known = state.sinks.iter().position(|s| s.name == name.as_bytes());
    let at = known.unwrap_or_else(|| {
        state.next += 1;
        state.sinks.push(Sink {
            index: state.next,
            name: name.as_bytes().to_vec(),
            description: name.to_owned(),
            volumes: vec![NORM / 2; 2],
            muted: false,
            bluetooth: false,
        });
        state.sinks.len() - 1
    });
    let sink = &mut state.sinks[at];
    for word in words {
        match word.split_once('=') {
            Some(("vol", value)) => {
                sink.volumes = value
                    .split(',')
                    .map(|v| scaled(&[1], v.parse().unwrap())[0])
                    .collect();
            }
            Some(("mute", value)) => sink.muted = value == "1",
            Some(("bt", value)) => sink.bluetooth = value == "1",
            _ => panic!("sink {name}: {word}?"),
        }
    }
    if let Some(description) = description {
        sink.description = description.to_owned();
    }
    let index = sink.index;
    event(state, if known.is_some() { 0x10 } else { 0 }, index);
}

fn serve(state: &Mutex<State>, id: u64, mut peer: UnixStream) {
    let mut decoder = Decoder::default();
    let mut chunk = [0; 4096];
    while let Ok(count @ 1..) = peer.read(&mut chunk) {
        decoder.push(&chunk[..count]);
        while let Ok(Some(payload)) = decoder.message() {
            let (command, tag, rest) = protocol::head(payload).unwrap();
            answer(&mut lock(state), id, command, tag, rest);
        }
    }
    lock(state).peers.retain(|p| p.0 != id);
}

fn answer(state: &mut State, id: u64, command: u32, tag: u32, mut request: Reader<'_>) {
    if state.hang {
        return;
    }
    let mut reply = Message::new(protocol::REPLY, tag);
    let error = |code| {
        let mut reply = Message::new(protocol::ERROR, tag);
        reply.u32(code);
        reply
    };
    let mut write = false;
    match command {
        protocol::AUTH => reply.u32(35),
        protocol::SET_CLIENT_NAME => reply.u32(1),
        protocol::SUBSCRIBE => {
            if let Some(peer) = state.peers.iter_mut().find(|p| p.0 == id) {
                peer.2 = true;
            }
        }
        protocol::GET_SERVER_INFO => {
            for text in ["fake", "1", "user", "host"] {
                reply.string(Some(text.as_bytes()));
            }
            reply.sample_spec(2, 48000);
            reply.string(state.default.as_ref().map(|d| d.as_bytes()));
            reply.string(None);
            reply.u32(0);
            reply.channel_map(2);
        }
        protocol::GET_SINK_INFO => {
            let _index = request.u32();
            let name = request.string().unwrap().unwrap_or_default();
            match state.sinks.iter().find(|s| s.name == name) {
                Some(sink) => protocol::write_sink(&mut reply, sink),
                None => reply = error(NO_ENTITY),
            }
        }
        protocol::SET_SINK_VOLUME | protocol::SET_SINK_MUTE => {
            write = true;
            let index = request.u32().unwrap();
            request.string().unwrap();
            let refuse = state.refuse;
            let mut changed = None;
            let mut log = None;
            if let Some(sink) = state.sinks.iter_mut().find(|s| s.index == index) {
                let name = String::from_utf8_lossy(&sink.name).into_owned();
                if command == protocol::SET_SINK_VOLUME {
                    let volumes = request.volumes().unwrap();
                    let each: Vec<String> =
                        volumes.iter().map(|v| percent(&[*v]).to_string()).collect();
                    log = Some(format!("volume {name} {}", each.join(",")));
                    if !refuse {
                        sink.volumes = volumes;
                        changed = Some(index);
                    }
                } else {
                    let mute = request.boolean().unwrap();
                    log = Some(format!("mute {name} {}", u8::from(mute)));
                    if !refuse {
                        sink.muted = mute;
                        changed = Some(index);
                    }
                }
            }
            state.writes.extend(log);
            if refuse {
                reply = error(INVALID);
            } else if let Some(index) = changed {
                event(state, 0x10, index);
            } else {
                reply = error(NO_ENTITY);
            }
        }
        _ => reply = error(INVALID),
    }
    let frame = reply.frame();
    if write && state.hold {
        state.held.push((id, frame));
    } else {
        send(state, id, &frame);
    }
}
