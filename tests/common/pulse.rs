//! A made-up sound server on a socket of one's own, which can be told what to say, also
//! nonsense. It speaks as much of PulseAudio's protocol as the bar uses. It is driven by lines:
//!
//! ```text
//! sink NAME KEY=VALUE ...    add or change an output: vol=40 or vol=40,20 (percent per
//!                            channel), mute=0|1, bt=0|1, desc=TEXT (to the end of the line)
//! source NAME KEY=VALUE ...  the same for an input, and monitor=1 for an output's monitor
//! remove NAME                an output or input
//! default NAME               the default output; "none" for none
//! input NAME                 the default input
//! play ID SINK [server]      a stream that plays; "server" for one without a program
//! record ID SOURCE KEY=VALUE ...  a stream that records: corked=1, meter=1, app=TEXT (to the
//!                            end of the line)
//! end ID                     a stream of either kind goes
//! version N                  the protocol version said to the next client
//! hang on | hang off         stop answering
//! hold on | hold off         keep back the replies to writes, then send them
//! refuse on | refuse off     answer writes with an error
//! garbage | huge | cut       send nonsense, an absurd frame, half a frame
//! badlist                    answer the next list with half of it
//! unknown                    send messages and events that the bar does not know
//! drop                       close all connections
//! stop | start               remove the socket, and listen again
//! ```
#![allow(dead_code)] // each user takes its own part

use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use specbar::volume::protocol::{self, Decoder, Message, Reader};
use specbar::volume::{Device, NORM, Stream, percent, scaled};

/// `invalid request` of PulseAudio's error codes, and `no such entity`.
const INVALID: u32 = 3;
const NO_ENTITY: u32 = 5;

#[derive(Default)]
struct State {
    /// Outputs and inputs.
    devices: [Vec<Device>; 2],
    defaults: [Option<String>; 2],
    /// Streams that play.
    playing: Vec<Stream>,
    /// Streams that record, with their properties and whether paused or a meter.
    recording: Vec<(Stream, String, bool, bool)>,
    next: u32,
    version: Option<u32>,
    /// Connections that are open, and what each has subscribed to.
    peers: Vec<(u64, UnixStream, u32)>,
    accepted: u64,
    /// Every request that changes something, such as `volume NAME 40,20` or `mute NAME 1`.
    writes: Vec<String>,
    /// Every subscription asked for, and every list.
    masks: Vec<u32>,
    lists: Vec<u32>,
    hang: bool,
    hold: bool,
    refuse: bool,
    badlist: bool,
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
                            state.peers.push((id, peer.try_clone().unwrap(), 0));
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
        lock(&self.state).peers.iter().filter(|p| p.2 != 0).count()
    }

    /// The subscription masks asked for, in order.
    pub fn masks(&self) -> Vec<u32> {
        lock(&self.state).masks.clone()
    }

    /// The commands of the lists asked for, in order.
    pub fn lists(&self) -> Vec<u32> {
        lock(&self.state).lists.clone()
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
            "sink" => device(&mut state, 0, rest),
            "source" => device(&mut state, 1, rest),
            "remove" => {
                for kind in 0..2 {
                    let found = state.devices[kind]
                        .iter()
                        .position(|d| d.name == rest.as_bytes());
                    if let Some(at) = found {
                        let index = state.devices[kind].remove(at).index;
                        event(&mut state, 0x20 | kind as u32, index);
                    }
                }
            }
            "default" | "input" => {
                let kind = usize::from(word == "input");
                state.defaults[kind] = (rest != "none").then(|| rest.to_owned());
                event(&mut state, 0x17, protocol::NONE);
            }
            "play" | "record" => stream(&mut state, word == "record", rest),
            "end" => {
                let index: u32 = rest.parse().unwrap();
                state.playing.retain(|s| s.index != index);
                state.recording.retain(|s| s.0.index != index);
                event(&mut state, 0x22, index);
                event(&mut state, 0x23, index);
            }
            "version" => state.version = rest.parse().ok(),
            "badlist" => state.badlist = true,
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
    // Sink, source, sink input, source output; the server's facility 7 has bit 0x80.
    let bit = 1 << (kind & 0x0f);
    for (_, peer, mask) in &mut state.peers {
        if *mask & bit != 0 {
            let _ = peer.write_all(&frame);
        }
    }
}

fn device(state: &mut State, kind: usize, words: &str) {
    let (words, description) = match words.split_once("desc=") {
        Some((words, description)) => (words, Some(description)),
        None => (words, None),
    };
    let mut words = words.split_whitespace();
    let Some(name) = words.next() else {
        return;
    };
    let known = state.devices[kind]
        .iter()
        .position(|s| s.name == name.as_bytes());
    let at = known.unwrap_or_else(|| {
        state.next += 1;
        let index = state.next;
        state.devices[kind].push(Device {
            index,
            name: name.as_bytes().to_vec(),
            description: name.to_owned(),
            volumes: vec![NORM / 2; 2],
            muted: false,
            bluetooth: false,
            monitor: false,
        });
        state.devices[kind].len() - 1
    });
    let device = &mut state.devices[kind][at];
    for word in words {
        match word.split_once('=') {
            Some(("vol", value)) => {
                device.volumes = value
                    .split(',')
                    .map(|v| scaled(&[1], v.parse().unwrap())[0])
                    .collect();
            }
            Some(("mute", value)) => device.muted = value == "1",
            Some(("bt", value)) => device.bluetooth = value == "1",
            Some(("monitor", value)) => device.monitor = value == "1",
            _ => panic!("{name}: {word}?"),
        }
    }
    if let Some(description) = description {
        device.description = description.to_owned();
    }
    let index = device.index;
    let change = if known.is_some() { 0x10 } else { 0 };
    event(state, change | kind as u32, index);
}

fn stream(state: &mut State, records: bool, words: &str) {
    let (words, app) = match words.split_once("app=") {
        Some((words, app)) => (words, app),
        None => (words, "Recorder"),
    };
    let mut words = words.split_whitespace();
    let index: u32 = words.next().unwrap().parse().unwrap();
    let name = words.next().unwrap();
    let kind = usize::from(records);
    let device = state.devices[kind]
        .iter()
        .find(|d| d.name == name.as_bytes())
        .map_or(protocol::NONE, |d| d.index);
    let mut stream = Stream {
        index,
        device,
        client: 1,
    };
    let (mut corked, mut meter) = (false, false);
    for word in words {
        match word {
            "server" => stream.client = protocol::NONE,
            "corked=1" => corked = true,
            "meter=1" => meter = true,
            _ => {}
        }
    }
    if records {
        state.recording.retain(|s| s.0.index != index);
        state
            .recording
            .push((stream, app.to_owned(), corked, meter));
        event(state, 0x03, index);
    } else {
        state.playing.retain(|s| s.index != index);
        state.playing.push(stream);
        event(state, 0x02, index);
    }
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
    let version = state.version.unwrap_or(35).min(protocol::VERSION);
    match command {
        protocol::AUTH => reply.u32(state.version.unwrap_or(35)),
        protocol::SET_CLIENT_NAME => reply.u32(1),
        protocol::SUBSCRIBE => {
            let mask = request.u32().unwrap();
            state.masks.push(mask);
            if let Some(peer) = state.peers.iter_mut().find(|p| p.0 == id) {
                peer.2 = mask;
            }
        }
        protocol::GET_SERVER_INFO => {
            for text in ["fake", "1", "user", "host"] {
                reply.string(Some(text.as_bytes()));
            }
            reply.sample_spec(2, 48000);
            for default in &state.defaults {
                reply.string(default.as_ref().map(|d| d.as_bytes()));
            }
            reply.u32(0);
            reply.channel_map(2);
        }
        protocol::GET_SINK_INFO => {
            let _index = request.u32();
            let name = request.string().unwrap().unwrap_or_default();
            match state.devices[0].iter().find(|s| s.name == name) {
                Some(sink) => protocol::write_device(&mut reply, sink, version, false),
                None => reply = error(NO_ENTITY),
            }
        }
        protocol::GET_SOURCE_INFO => {
            let _index = request.u32();
            let name = request.string().unwrap().unwrap_or_default();
            match state.devices[1].iter().find(|s| s.name == name) {
                Some(source) => protocol::write_device(&mut reply, source, version, true),
                None => reply = error(NO_ENTITY),
            }
        }
        protocol::GET_SINK_INFO_LIST | protocol::GET_SOURCE_INFO_LIST => {
            state.lists.push(command);
            let source = command == protocol::GET_SOURCE_INFO_LIST;
            for device in &state.devices[usize::from(source)] {
                protocol::write_device(&mut reply, device, version, source);
            }
        }
        protocol::GET_SINK_INPUT_INFO_LIST => {
            state.lists.push(command);
            for stream in &state.playing {
                protocol::write_sink_input(&mut reply, stream, version);
            }
        }
        protocol::GET_SOURCE_OUTPUT_INFO_LIST => {
            state.lists.push(command);
            for (stream, app, corked, meter) in &state.recording {
                let id = if *meter {
                    "org.PulseAudio.pavucontrol"
                } else {
                    "a.program"
                };
                let properties = [("application.name", app.as_str()), ("application.id", id)];
                protocol::write_source_output(
                    &mut reply,
                    stream,
                    &properties,
                    *corked,
                    None,
                    version,
                );
            }
        }
        protocol::SET_SINK_VOLUME
        | protocol::SET_SINK_MUTE
        | protocol::SET_SOURCE_VOLUME
        | protocol::SET_SOURCE_MUTE => {
            write = true;
            let index = request.u32().unwrap();
            request.string().unwrap();
            let refuse = state.refuse;
            let kind = usize::from(matches!(
                command,
                protocol::SET_SOURCE_VOLUME | protocol::SET_SOURCE_MUTE
            ));
            let volume = matches!(
                command,
                protocol::SET_SINK_VOLUME | protocol::SET_SOURCE_VOLUME
            );
            let mut changed = None;
            let mut log = None;
            if let Some(device) = state.devices[kind].iter_mut().find(|s| s.index == index) {
                let name = String::from_utf8_lossy(&device.name).into_owned();
                if volume {
                    let volumes = request.volumes().unwrap();
                    let each: Vec<String> =
                        volumes.iter().map(|v| percent(&[*v]).to_string()).collect();
                    log = Some(format!("volume {name} {}", each.join(",")));
                    if !refuse {
                        device.volumes = volumes;
                        changed = Some(index);
                    }
                } else {
                    let mute = request.boolean().unwrap();
                    log = Some(format!("mute {name} {}", u8::from(mute)));
                    if !refuse {
                        device.muted = mute;
                        changed = Some(index);
                    }
                }
            }
            state.writes.extend(log);
            if refuse {
                reply = error(INVALID);
            } else if let Some(index) = changed {
                event(state, 0x10 | kind as u32, index);
            } else {
                reply = error(NO_ENTITY);
            }
        }
        protocol::SET_DEFAULT_SINK | protocol::SET_DEFAULT_SOURCE => {
            write = true;
            let kind = usize::from(command == protocol::SET_DEFAULT_SOURCE);
            let name = request.string().unwrap().unwrap_or_default();
            let name = String::from_utf8_lossy(name).into_owned();
            let word = ["default", "default-input"][kind];
            state.writes.push(format!("{word} {name}"));
            if state.refuse {
                reply = error(INVALID);
            } else if state.devices[kind]
                .iter()
                .any(|d| d.name == name.as_bytes())
            {
                state.defaults[kind] = Some(name);
                event(state, 0x17, protocol::NONE);
            } else {
                reply = error(NO_ENTITY);
            }
        }
        protocol::MOVE_SINK_INPUT | protocol::MOVE_SOURCE_OUTPUT => {
            let kind = usize::from(command == protocol::MOVE_SOURCE_OUTPUT);
            let index = request.u32().unwrap();
            request.u32().unwrap();
            let name = request.string().unwrap().unwrap_or_default();
            let found = state.devices[kind].iter().find(|d| d.name == name);
            let found = found.map(|d| d.index);
            let name = String::from_utf8_lossy(name).into_owned();
            let word = ["play", "record"][kind];
            state.writes.push(format!("move {word} {index} {name}"));
            let stream = if kind == 0 {
                state.playing.iter_mut().find(|s| s.index == index)
            } else {
                let mut streams = state.recording.iter_mut().map(|s| &mut s.0);
                streams.find(|s| s.index == index)
            };
            match (stream, found) {
                (Some(stream), Some(device)) => {
                    stream.device = device;
                    event(state, 0x12 | kind as u32, index);
                }
                _ => reply = error(NO_ENTITY),
            }
        }
        _ => reply = error(INVALID),
    }
    let mut frame = reply.frame();
    let list = matches!(
        command,
        protocol::GET_SINK_INFO_LIST
            | protocol::GET_SOURCE_INFO_LIST
            | protocol::GET_SOURCE_OUTPUT_INFO_LIST
    );
    if list && std::mem::take(&mut state.badlist) {
        // Whole as a frame, broken inside.
        let length = (frame.len() - protocol::HEADER) / 2;
        frame.truncate(protocol::HEADER + length);
        frame[..4].copy_from_slice(&(length as u32).to_be_bytes());
    }
    if write && state.hold {
        state.held.push((id, frame));
    } else {
        send(state, id, &frame);
    }
}
