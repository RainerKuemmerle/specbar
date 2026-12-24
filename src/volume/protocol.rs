//! The few messages of the PulseAudio native protocol that the bar needs: frames of five words
//! and a "tagstruct", in which every value is preceded by a byte that names its type. All that a
//! server sends is checked against what is there, and nothing is allocated that did not arrive.
//! See `specs/012-volume/research.md`.

use super::{MAX_CHANNELS, Sink};

pub const ERROR: u32 = 0;
pub const REPLY: u32 = 2;
pub const AUTH: u32 = 8;
pub const SET_CLIENT_NAME: u32 = 9;
pub const GET_SERVER_INFO: u32 = 20;
pub const GET_SINK_INFO: u32 = 21;
pub const SUBSCRIBE: u32 = 35;
pub const SET_SINK_VOLUME: u32 = 36;
pub const SET_SINK_MUTE: u32 = 39;
pub const SUBSCRIBE_EVENT: u32 = 66;

/// The version announced; without the bits that would ask for shared memory.
pub const VERSION: u32 = 32;
/// The oldest server: property lists came with this one.
pub const OLDEST: u32 = 13;
/// Of the sinks and of the server, which names the default.
pub const SUBSCRIPTION: u32 = 0x0001 | 0x0080;
/// The index that means "none".
pub const NONE: u32 = u32::MAX;

/// A frame's header.
pub const HEADER: usize = 20;
/// Far more than a sink with many ports and properties takes.
pub const MAX_FRAME: usize = 256 * 1024;
/// Of a description, as kept.
const MAX_DESCRIPTION: usize = 256;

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

    /// The value of `wanted` in a property list, without its NUL.
    fn property(&mut self, wanted: &[u8]) -> Result<Option<&'a [u8]>, Invalid> {
        self.tag(b'P')?;
        let mut found = None;
        while let Some(key) = self.string()? {
            let length = self.u32()?;
            let value = self.arbitrary()?;
            if value.len() != length as usize {
                return Err(Invalid("a property of another length"));
            }
            if key == wanted {
                found = Some(value.strip_suffix(&[0]).unwrap_or(value));
            }
        }
        Ok(found)
    }
}

/// The command and tag that every message begins with, and the rest.
pub fn head(payload: &[u8]) -> Result<(u32, u32, Reader<'_>), Invalid> {
    let mut reader = Reader::new(payload);
    let command = reader.u32()?;
    let tag = reader.u32()?;
    Ok((command, tag, reader))
}

/// Of the reply to `GET_SERVER_INFO`: the name of the default sink.
pub fn default_sink(mut reply: Reader<'_>) -> Result<Option<Vec<u8>>, Invalid> {
    // Server name and version, user and host.
    for _ in 0..4 {
        reply.string()?;
    }
    reply.sample_spec()?;
    Ok(reply
        .string()?
        .filter(|name| !name.is_empty())
        .map(<[u8]>::to_vec))
}

/// Of the reply to `GET_SINK_INFO`; what follows the properties is not read.
pub fn sink(mut reply: Reader<'_>) -> Result<Sink, Invalid> {
    let index = reply.u32()?;
    let name = reply.string()?.unwrap_or_default();
    let description = reply.string()?.unwrap_or(name);
    reply.sample_spec()?;
    reply.channel_map()?;
    // The module that owns it.
    reply.u32()?;
    let volumes = reply.volumes()?;
    let muted = reply.boolean()?;
    // Its monitor, latency and driver, and the flags.
    reply.u32()?;
    reply.string()?;
    reply.usec()?;
    reply.string()?;
    reply.u32()?;
    let bus = reply.property(b"device.bus")?;
    let bluetooth = bus == Some(b"bluetooth") || name.starts_with(b"bluez");
    let description = &description[..description.len().min(MAX_DESCRIPTION)];
    Ok(Sink {
        index,
        name: name.to_vec(),
        description: String::from_utf8_lossy(description).into_owned(),
        volumes,
        muted,
        bluetooth,
    })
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

/// A sink as a server describes it, for the tests and the fake server of the rig.
pub fn write_sink(message: &mut Message, sink: &Sink) {
    message.u32(sink.index);
    message.string(Some(&sink.name));
    message.string(Some(sink.description.as_bytes()));
    message.sample_spec(sink.volumes.len() as u8, 48000);
    message.channel_map(sink.volumes.len());
    message.u32(NONE);
    message.volumes(&sink.volumes);
    message.boolean(sink.muted);
    message.u32(NONE);
    message.string(None);
    message.u64(0);
    message.string(Some(b"fake"));
    message.u32(0);
    let bus = if sink.bluetooth { "bluetooth" } else { "pci" };
    message.properties(&[
        ("device.description", &sink.description),
        ("device.bus", bus),
    ]);
    message.u64(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Sink {
        Sink {
            index: 7,
            name: b"alsa_output.x".to_vec(),
            description: "Speakers".to_owned(),
            volumes: vec![0x10000, 0x8000],
            muted: true,
            bluetooth: true,
        }
    }

    fn reply(write: impl FnOnce(&mut Message)) -> Vec<u8> {
        let mut message = Message::new(REPLY, 3);
        write(&mut message);
        message.frame().split_off(HEADER)
    }

    #[test]
    fn a_sink_survives_the_round_trip() {
        let payload = reply(|m| write_sink(m, &example()));
        let (command, tag, rest) = head(&payload).unwrap();
        assert_eq!((command, tag), (REPLY, 3));
        assert_eq!(sink(rest).unwrap(), example());
    }

    #[test]
    fn the_default_sink_of_a_server() {
        let info = |name: Option<&[u8]>| {
            let payload = reply(|m| {
                for text in ["server", "1", "user", "host"] {
                    m.string(Some(text.as_bytes()));
                }
                m.sample_spec(2, 48000);
                m.string(name);
                m.string(None);
            });
            default_sink(head(&payload).unwrap().2).unwrap()
        };
        assert_eq!(info(Some(b"alpha")), Some(b"alpha".to_vec()));
        assert_eq!(info(Some(b"")), None);
        assert_eq!(info(None), None);
    }

    #[test]
    fn every_cut_and_every_flipped_byte_is_an_error_or_a_sink_but_no_panic() {
        let payload = reply(|m| write_sink(m, &example()));
        // The last value is not read.
        for end in 0..payload.len() - 9 {
            let cut = &payload[..end];
            assert!(head(cut).and_then(|h| sink(h.2)).is_err(), "{end}");
        }
        for at in 0..payload.len() {
            for value in [0, 1, b'L', b't', b'N', b'P', b'x', 0x7f, 0xff] {
                let mut bad = payload.clone();
                bad[at] = value;
                let _ = head(&bad).and_then(|h| sink(h.2));
                let _ = head(&bad).and_then(|h| default_sink(h.2));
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
