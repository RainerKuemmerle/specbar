//! The few messages of the PulseAudio native protocol that the bar needs: frames of five words
//! and a "tagstruct", in which every value is preceded by a byte that names its type. All that a
//! server sends is checked against what is there, and nothing is allocated that did not arrive.
//! See `specs/012-volume/research.md` and `specs/024-volume-panel/research.md`.

use super::{Device, MAX_CHANNELS, MAX_DEVICES, MAX_STREAMS, Recorder, Stream};

pub const ERROR: u32 = 0;
pub const REPLY: u32 = 2;
pub const AUTH: u32 = 8;
pub const SET_CLIENT_NAME: u32 = 9;
pub const GET_SERVER_INFO: u32 = 20;
pub const GET_SINK_INFO: u32 = 21;
pub const GET_SINK_INFO_LIST: u32 = 22;
pub const GET_SOURCE_INFO: u32 = 23;
pub const GET_SOURCE_INFO_LIST: u32 = 24;
pub const GET_SINK_INPUT_INFO_LIST: u32 = 30;
pub const GET_SOURCE_OUTPUT_INFO_LIST: u32 = 32;
pub const SUBSCRIBE: u32 = 35;
pub const SET_SINK_VOLUME: u32 = 36;
pub const SET_SOURCE_VOLUME: u32 = 38;
pub const SET_SINK_MUTE: u32 = 39;
pub const SET_SOURCE_MUTE: u32 = 40;
pub const SET_DEFAULT_SINK: u32 = 44;
pub const SET_DEFAULT_SOURCE: u32 = 45;
pub const SUBSCRIBE_EVENT: u32 = 66;
pub const MOVE_SINK_INPUT: u32 = 67;
pub const MOVE_SOURCE_OUTPUT: u32 = 68;

/// The version announced; without the bits that would ask for shared memory.
pub const VERSION: u32 = 32;
/// The oldest server: property lists came with this one.
pub const OLDEST: u32 = 13;
/// What can be subscribed to.
pub const MASK_SINK: u32 = 0x0001;
pub const MASK_SOURCE: u32 = 0x0002;
pub const MASK_SOURCE_OUTPUT: u32 = 0x0008;
/// The server, which names the defaults.
pub const MASK_SERVER: u32 = 0x0080;
/// The index that means "none".
pub const NONE: u32 = u32::MAX;

/// A frame's header.
pub const HEADER: usize = 20;
/// Far more than a list of many devices with their ports and properties takes.
pub const MAX_FRAME: usize = 1024 * 1024;
/// Of a description, as kept.
const MAX_DESCRIPTION: usize = 256;
/// Of a device's name; one with a longer name cannot be chosen and is left out.
const MAX_NAME: usize = 512;
/// Level meters of mixers, which record to show a level and are not heard of.
const METERS: [&[u8]; 3] = [
    b"org.PulseAudio.pavucontrol",
    b"org.gnome.VolumeControl",
    b"org.kde.kmixd",
];

#[derive(Debug, PartialEq, Eq)]
pub struct Invalid(pub &'static str);

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid message: {}", self.0)
    }
}

/// A message being written.
pub struct Message(Vec<u8>);

impl Message {
    /// `command` with the number that its reply will carry.
    pub fn new(command: u32, tag: u32) -> Self {
        let mut message = Self(Vec::new());
        message.u32(command);
        message.u32(tag);
        message
    }

    pub fn u32(&mut self, value: u32) {
        self.0.push(b'L');
        self.0.extend(value.to_be_bytes());
    }

    pub fn u64(&mut self, value: u64) {
        self.0.push(b'U');
        self.0.extend(value.to_be_bytes());
    }

    /// A string without NUL bytes, or none.
    pub fn string(&mut self, value: Option<&[u8]>) {
        match value {
            Some(value) => {
                self.0.push(b't');
                self.0.extend(value.iter().copied().filter(|b| *b != 0));
                self.0.push(0);
            }
            None => self.0.push(b'N'),
        }
    }

    pub fn boolean(&mut self, value: bool) {
        self.0.push(if value { b'1' } else { b'0' });
    }

    pub fn arbitrary(&mut self, value: &[u8]) {
        self.0.push(b'x');
        self.0.extend(length(value.len()).to_be_bytes());
        self.0.extend(value);
    }

    pub fn volumes(&mut self, volumes: &[u32]) {
        let volumes = &volumes[..volumes.len().min(MAX_CHANNELS)];
        self.0.push(b'v');
        self.0.push(volumes.len() as u8);
        for volume in volumes {
            self.0.extend(volume.to_be_bytes());
        }
    }

    pub fn channel_map(&mut self, channels: usize) {
        let channels = channels.min(MAX_CHANNELS);
        self.0.push(b'm');
        self.0.push(channels as u8);
        self.0.extend((1..=channels).map(|c| c as u8));
    }

    pub fn u8(&mut self, value: u8) {
        self.0.extend([b'B', value]);
    }

    pub fn volume(&mut self, value: u32) {
        self.0.push(b'V');
        self.0.extend(value.to_be_bytes());
    }

    /// PCM, without properties.
    pub fn format(&mut self) {
        self.0.push(b'f');
        self.u8(1);
        self.properties(&[]);
    }

    pub fn sample_spec(&mut self, channels: u8, rate: u32) {
        // 32 bit floats, little endian.
        self.0.extend([b'a', 5, channels]);
        self.0.extend(rate.to_be_bytes());
    }

    /// Entries of text, each with its NUL as PulseAudio has them.
    pub fn properties(&mut self, entries: &[(&str, &str)]) {
        self.0.push(b'P');
        for (key, value) in entries {
            self.string(Some(key.as_bytes()));
            let mut value = value.as_bytes().to_vec();
            value.push(0);
            self.u32(length(value.len()));
            self.arbitrary(&value);
        }
        self.string(None);
    }

    /// With its header.
    pub fn frame(self) -> Vec<u8> {
        let mut frame = Vec::with_capacity(HEADER + self.0.len());
        for word in [length(self.0.len()), NONE, 0, 0, 0] {
            frame.extend(word.to_be_bytes());
        }
        frame.extend(self.0);
        frame
    }
}

fn length(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

/// The values of a message, from the first.
pub struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    pub fn new(payload: &'a [u8]) -> Self {
        Self(payload)
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], Invalid> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(Invalid("cut short"))?;
        self.0 = rest;
        Ok(taken)
    }

    fn byte(&mut self) -> Result<u8, Invalid> {
        Ok(self.take(1)?[0])
    }

    fn word(&mut self) -> Result<u32, Invalid> {
        let mut word = [0; 4];
        word.copy_from_slice(self.take(4)?);
        Ok(u32::from_be_bytes(word))
    }

    fn tag(&mut self, tag: u8) -> Result<(), Invalid> {
        if self.byte()? == tag {
            Ok(())
        } else {
            Err(Invalid("a value of another type"))
        }
    }

    pub fn u32(&mut self) -> Result<u32, Invalid> {
        self.tag(b'L')?;
        self.word()
    }

    pub fn string(&mut self) -> Result<Option<&'a [u8]>, Invalid> {
        match self.byte()? {
            b'N' => Ok(None),
            b't' => {
                let end = self.0.iter().position(|b| *b == 0);
                let text = self.take(end.ok_or(Invalid("a string without end"))?)?;
                self.take(1)?;
                Ok(Some(text))
            }
            _ => Err(Invalid("not a string")),
        }
    }

    pub fn boolean(&mut self) -> Result<bool, Invalid> {
        match self.byte()? {
            b'1' => Ok(true),
            b'0' => Ok(false),
            _ => Err(Invalid("not a boolean")),
        }
    }

    pub fn arbitrary(&mut self) -> Result<&'a [u8], Invalid> {
        self.tag(b'x')?;
        let length = self.word()?;
        self.take(length as usize)
    }

    pub fn volumes(&mut self) -> Result<Vec<u32>, Invalid> {
        self.tag(b'v')?;
        let channels = usize::from(self.byte()?);
        if !(1..=MAX_CHANNELS).contains(&channels) {
            return Err(Invalid("a number of channels"));
        }
        (0..channels).map(|_| self.word()).collect()
    }

    fn channel_map(&mut self) -> Result<(), Invalid> {
        self.tag(b'm')?;
        let channels = self.byte()?;
        self.take(channels.into()).map(drop)
    }

    fn sample_spec(&mut self) -> Result<(), Invalid> {
        self.tag(b'a')?;
        self.take(6).map(drop)
    }

    fn usec(&mut self) -> Result<(), Invalid> {
        self.tag(b'U')?;
        self.take(8).map(drop)
    }

    /// A volume per channel that is not used; also none, as a stream may have.
    fn skip_volumes(&mut self) -> Result<(), Invalid> {
        self.tag(b'v')?;
        let channels = usize::from(self.byte()?);
        self.take(channels * 4).map(drop)
    }

    /// Every entry of a property list, values without their NUL.
    fn properties(&mut self, mut each: impl FnMut(&'a [u8], &'a [u8])) -> Result<(), Invalid> {
        self.tag(b'P')?;
        while let Some(key) = self.string()? {
            let length = self.u32()?;
            let value = self.arbitrary()?;
            if value.len() != length as usize {
                return Err(Invalid("a property of another length"));
            }
            each(key, value.strip_suffix(&[0]).unwrap_or(value));
        }
        Ok(())
    }

    fn format(&mut self) -> Result<(), Invalid> {
        self.tag(b'f')?;
        self.tag(b'B')?;
        self.byte()?;
        self.properties(|_, _| {})
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The command and tag that every message begins with, and the rest.
pub fn head(payload: &[u8]) -> Result<(u32, u32, Reader<'_>), Invalid> {
    let mut reader = Reader::new(payload);
    let command = reader.u32()?;
    let tag = reader.u32()?;
    Ok((command, tag, reader))
}

/// Of the reply to `GET_SERVER_INFO`: the names of the default output and input.
pub fn defaults(mut reply: Reader<'_>) -> Result<[Option<Vec<u8>>; 2], Invalid> {
    // Server name and version, user and host.
    for _ in 0..4 {
        reply.string()?;
    }
    reply.sample_spec()?;
    let mut name = || {
        let name = reply.string()?;
        Ok(name.filter(|n| !n.is_empty()).map(<[u8]>::to_vec))
    };
    Ok([name()?, name()?])
}

fn text(bytes: &[u8]) -> String {
    let bytes = &bytes[..bytes.len().min(MAX_DESCRIPTION)];
    String::from_utf8_lossy(bytes).into_owned()
}

/// One sink, or with `source` one source, as a server of the given protocol version describes
/// it. `None` for one that cannot be used.
fn device(reply: &mut Reader<'_>, version: u32, source: bool) -> Result<Option<Device>, Invalid> {
    let index = reply.u32()?;
    let name = reply.string()?.unwrap_or_default();
    let description = reply.string()?.unwrap_or(name);
    reply.sample_spec()?;
    reply.channel_map()?;
    // The module that owns it.
    reply.u32()?;
    reply.tag(b'v')?;
    let channels = usize::from(reply.byte()?);
    if channels > MAX_CHANNELS {
        return Err(Invalid("a number of channels"));
    }
    let volumes = (0..channels)
        .map(|_| reply.word())
        .collect::<Result<Vec<_>, _>>()?;
    let muted = reply.boolean()?;
    // The monitor of a sink, or the sink that a source is the monitor of; then latency, driver
    // and flags.
    let other = reply.u32()?;
    reply.string()?;
    reply.usec()?;
    reply.string()?;
    reply.u32()?;
    let mut bus = None;
    if version >= 13 {
        reply.properties(|key, value| {
            if key == b"device.bus" {
                bus = Some(value);
            }
        })?;
        reply.usec()?;
    }
    if version >= 15 {
        // Base volume, state, volume steps and card.
        reply.tag(b'V')?;
        reply.word()?;
        for _ in 0..3 {
            reply.u32()?;
        }
    }
    if version >= 16 {
        for _ in 0..reply.u32()? {
            reply.string()?;
            reply.string()?;
            reply.u32()?;
            if version >= 24 {
                reply.u32()?;
            }
        }
        // The active one.
        reply.string()?;
    }
    if version >= if source { 22 } else { 21 } {
        reply.tag(b'B')?;
        for _ in 0..reply.byte()? {
            reply.format()?;
        }
    }
    let bluetooth = bus == Some(b"bluetooth") || name.starts_with(b"bluez");
    let usable = !volumes.is_empty() && !name.is_empty() && name.len() <= MAX_NAME;
    Ok(usable.then(|| Device {
        index,
        name: name.to_vec(),
        description: text(description),
        volumes,
        muted,
        bluetooth,
        monitor: source && other != NONE,
    }))
}

/// Of the reply to `GET_SINK_INFO`.
pub fn sink(mut reply: Reader<'_>, version: u32) -> Result<Option<Device>, Invalid> {
    device(&mut reply, version, false)
}

/// Of the reply to `GET_SOURCE_INFO`.
pub fn source(mut reply: Reader<'_>, version: u32) -> Result<Option<Device>, Invalid> {
    device(&mut reply, version, true)
}

/// Of the reply to `GET_SINK_INFO_LIST` or, with `source`, `GET_SOURCE_INFO_LIST`. More than
/// [`MAX_DEVICES`] are not read.
pub fn devices(mut reply: Reader<'_>, version: u32, source: bool) -> Result<Vec<Device>, Invalid> {
    let mut all = Vec::new();
    while !reply.is_empty() && all.len() < MAX_DEVICES {
        all.extend(device(&mut reply, version, source)?);
    }
    Ok(all)
}

/// Of the reply to `GET_SINK_INPUT_INFO_LIST`.
pub fn sink_inputs(mut reply: Reader<'_>, version: u32) -> Result<Vec<Stream>, Invalid> {
    let mut all = Vec::new();
    while !reply.is_empty() && all.len() < MAX_STREAMS {
        let index = reply.u32()?;
        reply.string()?;
        reply.u32()?;
        let client = reply.u32()?;
        let device = reply.u32()?;
        reply.sample_spec()?;
        reply.channel_map()?;
        reply.skip_volumes()?;
        reply.usec()?;
        reply.usec()?;
        reply.string()?;
        reply.string()?;
        // Mute, properties, corked, volume readable and writable, format.
        reply.boolean()?;
        if version >= 13 {
            reply.properties(|_, _| {})?;
        }
        if version >= 19 {
            reply.boolean()?;
        }
        if version >= 20 {
            reply.boolean()?;
            reply.boolean()?;
        }
        if version >= 21 {
            reply.format()?;
        }
        all.push(Stream {
            index,
            device,
            client,
        });
    }
    Ok(all)
}

/// Of the reply to `GET_SOURCE_OUTPUT_INFO_LIST`: what records.
pub fn source_outputs(mut reply: Reader<'_>, version: u32) -> Result<Vec<Recorder>, Invalid> {
    let mut all = Vec::new();
    while !reply.is_empty() && all.len() < MAX_STREAMS {
        let index = reply.u32()?;
        let media = reply.string()?.unwrap_or_default();
        reply.u32()?;
        let client = reply.u32()?;
        let device = reply.u32()?;
        reply.sample_spec()?;
        reply.channel_map()?;
        reply.usec()?;
        reply.usec()?;
        let method = reply.string()?;
        reply.string()?;
        let (mut application, mut id) = (None, None);
        if version >= 13 {
            reply.properties(|key, value| match key {
                b"application.name" => application = Some(value),
                b"application.id" => id = Some(value),
                _ => {}
            })?;
        }
        let corked = version >= 19 && reply.boolean()?;
        if version >= 22 {
            reply.skip_volumes()?;
            reply.boolean()?;
            reply.boolean()?;
            reply.boolean()?;
            reply.format()?;
        }
        let meter = method == Some(b"peaks") || id.is_some_and(|id| METERS.contains(&id));
        all.push(Recorder {
            stream: Stream {
                index,
                device,
                client,
            },
            name: text(application.filter(|a| !a.is_empty()).unwrap_or(media)),
            corked,
            meter,
        });
    }
    Ok(all)
}

/// Collects what arrives and hands out whole messages.
#[derive(Default)]
pub struct Decoder {
    data: Vec<u8>,
    /// Handed out already.
    done: usize,
}

impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.data.drain(..std::mem::take(&mut self.done));
        self.data.extend_from_slice(bytes);
    }

    /// The next message. Frames of audio data, which no one asked for, are skipped.
    pub fn message(&mut self) -> Result<Option<&[u8]>, Invalid> {
        loop {
            let rest = &self.data[self.done..];
            let Some(header) = rest.get(..HEADER) else {
                return Ok(None);
            };
            let word = |at: usize| {
                u32::from_be_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]])
            };
            let (length, channel) = (word(0) as usize, word(4));
            if length > MAX_FRAME {
                return Err(Invalid("a frame too long"));
            }
            if rest.len() < HEADER + length {
                return Ok(None);
            }
            let start = self.done + HEADER;
            self.done = start + length;
            if channel == NONE {
                return Ok(Some(&self.data[start..self.done]));
            }
        }
    }
}

/// A sink, or a source, as a server of `version` describes it; for the tests and the fake
/// server of the rig. A monitor source says which sink it is of.
pub fn write_device(message: &mut Message, device: &Device, version: u32, source: bool) {
    message.u32(device.index);
    message.string(Some(&device.name));
    message.string(Some(device.description.as_bytes()));
    message.sample_spec(device.volumes.len() as u8, 48000);
    message.channel_map(device.volumes.len());
    message.u32(NONE);
    message.volumes(&device.volumes);
    message.boolean(device.muted);
    message.u32(if device.monitor { 0 } else { NONE });
    message.string(None);
    message.u64(0);
    message.string(Some(b"fake"));
    message.u32(0);
    let bus = if device.bluetooth { "bluetooth" } else { "pci" };
    if version >= 13 {
        message.properties(&[
            ("device.description", &device.description),
            ("device.bus", bus),
        ]);
        message.u64(0);
    }
    if version >= 15 {
        message.volume(0x10000);
        message.u32(0);
        message.u32(65537);
        message.u32(NONE);
    }
    if version >= 16 {
        message.u32(1);
        message.string(Some(b"port"));
        message.string(Some(b"Port"));
        message.u32(100);
        if version >= 24 {
            message.u32(0);
        }
        message.string(Some(b"port"));
    }
    if version >= if source { 22 } else { 21 } {
        message.u8(1);
        message.format();
    }
}

/// A sink input; `corked` is whether it is paused.
pub fn write_sink_input(message: &mut Message, stream: &Stream, version: u32) {
    message.u32(stream.index);
    message.string(Some(b"media"));
    message.u32(NONE);
    message.u32(stream.client);
    message.u32(stream.device);
    message.sample_spec(2, 48000);
    message.channel_map(2);
    message.volumes(&[0x10000; 2]);
    message.u64(0);
    message.u64(0);
    message.string(None);
    message.string(Some(b"fake"));
    message.boolean(false);
    if version >= 13 {
        message.properties(&[("application.name", "player")]);
    }
    if version >= 19 {
        message.boolean(false);
    }
    if version >= 20 {
        message.boolean(true);
        message.boolean(true);
    }
    if version >= 21 {
        message.format();
    }
}

/// A source output of a program with the given properties.
pub fn write_source_output(
    message: &mut Message,
    stream: &Stream,
    properties: &[(&str, &str)],
    corked: bool,
    method: Option<&str>,
    version: u32,
) {
    message.u32(stream.index);
    message.string(Some(b"media"));
    message.u32(NONE);
    message.u32(stream.client);
    message.u32(stream.device);
    message.sample_spec(1, 48000);
    message.channel_map(1);
    message.u64(0);
    message.u64(0);
    message.string(method.map(str::as_bytes));
    message.string(Some(b"fake"));
    if version >= 13 {
        message.properties(properties);
    }
    if version >= 19 {
        message.boolean(corked);
    }
    if version >= 22 {
        message.volumes(&[0x10000]);
        message.boolean(false);
        message.boolean(true);
        message.boolean(true);
        message.format();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(index: u32) -> Device {
        Device {
            index,
            name: b"alsa_output.x".to_vec(),
            description: "Speakers".to_owned(),
            volumes: vec![0x10000, 0x8000],
            muted: true,
            bluetooth: true,
            monitor: false,
        }
    }

    fn reply(write: impl FnOnce(&mut Message)) -> Vec<u8> {
        let mut message = Message::new(REPLY, 3);
        write(&mut message);
        message.frame().split_off(HEADER)
    }

    fn body(payload: &[u8]) -> Reader<'_> {
        head(payload).unwrap().2
    }

    const STREAM: Stream = Stream {
        index: 5,
        device: 7,
        client: 9,
    };

    #[test]
    fn devices_and_streams_survive_the_round_trip_in_every_version() {
        for version in [13, 15, 16, 19, 20, 21, 22, 24, 32] {
            let payload = reply(|m| write_device(m, &example(7), version, false));
            let (command, tag, rest) = head(&payload).unwrap();
            assert_eq!((command, tag), (REPLY, 3));
            assert_eq!(sink(rest, version).unwrap(), Some(example(7)), "{version}");
            for source in [false, true] {
                let mut monitor = example(8);
                monitor.monitor = source;
                let payload = reply(|m| {
                    write_device(m, &example(7), version, source);
                    write_device(m, &monitor, version, source);
                });
                let all = devices(body(&payload), version, source).unwrap();
                assert_eq!(all, [example(7), monitor], "{version} {source}");
            }
            let payload = reply(|m| {
                write_sink_input(m, &STREAM, version);
                write_sink_input(m, &STREAM, version);
            });
            let inputs = sink_inputs(body(&payload), version).unwrap();
            assert_eq!(inputs, [STREAM, STREAM], "{version}");
            let properties = [("application.name", "Recorder")];
            let payload = reply(|m| {
                write_source_output(m, &STREAM, &properties, false, None, version);
                write_source_output(m, &STREAM, &[], true, Some("peaks"), version);
                let meter = [("application.id", "org.PulseAudio.pavucontrol")];
                write_source_output(m, &STREAM, &meter, false, None, version);
            });
            let all = source_outputs(body(&payload), version).unwrap();
            let seen: Vec<_> = all
                .iter()
                .map(|r| (r.name.as_str(), r.corked, r.meter))
                .collect();
            assert_eq!(
                seen,
                [
                    ("Recorder", false, false),
                    ("media", version >= 19, true),
                    ("media", false, true),
                ],
                "{version}"
            );
        }
    }

    #[test]
    fn a_device_without_channels_or_a_usable_name_is_left_out() {
        let mut none = example(1);
        none.volumes.clear();
        let mut long = example(2);
        long.name = vec![b'x'; 600];
        let mut wordy = example(3);
        wordy.description = "d".repeat(1000);
        let payload = reply(|m| {
            for device in [&none, &long, &wordy] {
                write_device(m, device, 32, false);
            }
        });
        let all = devices(body(&payload), 32, false).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].description.len(), MAX_DESCRIPTION);
    }

    #[test]
    fn a_list_is_bounded() {
        let payload = reply(|m| {
            for index in 0..200 {
                write_device(m, &example(index), 32, false);
                write_sink_input(m, &STREAM, 32);
            }
        });
        let payload_of_devices = reply(|m| {
            for index in 0..200 {
                write_device(m, &example(index), 32, false);
            }
        });
        let all = devices(body(&payload_of_devices), 32, false).unwrap();
        assert_eq!(all.len(), MAX_DEVICES);
        // Nonsense: an error, not a panic.
        assert!(sink_inputs(body(&payload), 32).is_err());
    }

    #[test]
    fn the_defaults_of_a_server() {
        let info = |sink: Option<&[u8]>, source: Option<&[u8]>| {
            let payload = reply(|m| {
                for text in ["server", "1", "user", "host"] {
                    m.string(Some(text.as_bytes()));
                }
                m.sample_spec(2, 48000);
                m.string(sink);
                m.string(source);
            });
            defaults(body(&payload)).unwrap()
        };
        assert_eq!(
            info(Some(b"alpha"), Some(b"beta")),
            [Some(b"alpha".to_vec()), Some(b"beta".to_vec())]
        );
        assert_eq!(info(Some(b""), None), [None, None]);
    }

    #[test]
    fn every_cut_and_every_flipped_byte_is_an_error_or_a_value_but_no_panic() {
        let device = reply(|m| write_device(m, &example(1), 32, false));
        let output = reply(|m| write_source_output(m, &STREAM, &[("a", "b")], false, None, 32));
        let input = reply(|m| write_sink_input(m, &STREAM, 32));
        for payload in [&device, &output, &input] {
            // A header alone is an empty list.
            for end in 11..payload.len() {
                let cut = &payload[..end];
                let read = |e: usize| head(cut).map(|h| h.2).map(|r| (r, e));
                if std::ptr::eq(payload, &device) {
                    assert!(
                        read(end).and_then(|r| devices(r.0, 32, false)).is_err(),
                        "{end}"
                    );
                } else if std::ptr::eq(payload, &input) {
                    assert!(
                        read(end).and_then(|r| sink_inputs(r.0, 32)).is_err(),
                        "{end}"
                    );
                } else {
                    assert!(
                        read(end).and_then(|r| source_outputs(r.0, 32)).is_err(),
                        "{end}"
                    );
                }
            }
            for at in 0..payload.len() {
                for value in [0, 1, b'L', b't', b'N', b'P', b'x', b'B', 0x7f, 0xff] {
                    let mut bad = payload.clone();
                    bad[at] = value;
                    for version in [13, 32] {
                        let _ = head(&bad).and_then(|h| sink(h.2, version));
                        let _ = head(&bad).and_then(|h| devices(h.2, version, true));
                        let _ = head(&bad).and_then(|h| sink_inputs(h.2, version));
                        let _ = head(&bad).and_then(|h| source_outputs(h.2, version));
                        let _ = head(&bad).and_then(|h| defaults(h.2));
                    }
                }
            }
        }
    }

    #[test]
    fn absurd_lengths_are_not_believed() {
        // An arbitrary that claims 4 GiB, channels that are none or too many.
        let mut huge = vec![b'x'];
        huge.extend(u32::MAX.to_be_bytes());
        assert!(Reader::new(&huge).arbitrary().is_err());
        assert!(Reader::new(&[b'v', 0]).volumes().is_err());
        assert!(Reader::new(&[b'v', 33]).volumes().is_err());
        assert!(Reader::new(b"tab").string().is_err());
    }

    #[test]
    fn frames_arrive_in_pieces_and_a_huge_one_ends_it() {
        let frame = Message::new(REPLY, 1).frame();
        let mut audio = frame.clone();
        // On a stream's channel, not a command.
        audio[4..8].copy_from_slice(&0u32.to_be_bytes());
        let both: Vec<u8> = audio.iter().chain(&frame).chain(&frame).copied().collect();
        let mut decoder = Decoder::default();
        let mut seen = 0;
        for byte in both {
            decoder.push(&[byte]);
            while let Some(payload) = decoder.message().unwrap() {
                assert_eq!(head(payload).unwrap().0, REPLY);
                seen += 1;
            }
        }
        assert_eq!(seen, 2);
        let mut huge = frame;
        huge[..4].copy_from_slice(&(MAX_FRAME as u32 + 1).to_be_bytes());
        decoder.push(&huge);
        assert!(decoder.message().is_err());
    }
}
