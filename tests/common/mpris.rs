//! A made-up media player for a bus of one's own, which can be told what to say, also nonsense. It
//! is driven by lines of text:
//!
//! ```text
//! status Playing|Paused|Stopped
//! title TEXT | album TEXT | identity TEXT | rename-on-read TEXT
//! artist NAME, NAME ...
//! can KEY=0|1 ...      KEY is control, play, pause, next or previous
//! odd                  every value of another type than its own
//! huge                 very long texts and a long list of artists, with control characters
//! flood N              N times that something changed
//! noise                signals that say nothing
//! hang on|off          stop answering
//! also NAME            a second name of the same connection
//! vanish | appear      leave the bus and come back
//! ```
//!
//! What it is asked to do is kept, and done: `Play` and `Pause` change its status.
#![allow(dead_code)] // each user takes its own part

use std::cell::RefCell;
use std::collections::HashMap;
use std::future::poll_fn;
use std::pin::Pin;
use std::task::Poll;

use zbus::export::futures_core::Stream;
use zbus::message::Type;
use zbus::wire::Variant;
use zbus::{Connection, Message, MessageStream, connection};

pub const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const ROOT: &str = "org.mpris.MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

struct World {
    identity: String,
    status: String,
    title: String,
    artists: Vec<String>,
    album: String,
    /// control, play, pause, next, previous
    can: [bool; 5],
    odd: bool,
    hang: bool,
    /// A new identity, taken and told just before the next answer about the player.
    rename: Option<String>,
    /// The methods of the player interface that were called.
    asked: Vec<String>,
    /// Of `GetAll`, for the player interface.
    reads: usize,
}

pub struct Player {
    connection: Connection,
    name: String,
    world: RefCell<World>,
}

impl Player {
    /// Not yet on the bus: see [`Self::appear`].
    pub async fn new(address: &str, name: &str) -> zbus::Result<Self> {
        let connection = connection::Builder::address(address).build().await?;
        let world = World {
            identity: name.to_owned(),
            status: "Stopped".to_owned(),
            title: String::new(),
            artists: Vec::new(),
            album: String::new(),
            can: [true; 5],
            odd: false,
            hang: false,
            rename: None,
            asked: Vec::new(),
            reads: 0,
        };
        Ok(Self {
            connection,
            name: format!("{PREFIX}{name}"),
            world: RefCell::new(world),
        })
    }

    pub async fn appear(&self) -> zbus::Result<()> {
        self.connection.request_name(self.name.as_str()).await?;
        Ok(())
    }

    /// What it has been asked since the last call.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.world.borrow_mut().asked)
    }

    pub fn reads(&self) -> usize {
        self.world.borrow().reads
    }

    /// Answers calls; never returns while the connection lasts.
    pub async fn serve(&self) {
        let mut stream = MessageStream::from(&self.connection);
        loop {
            let next = poll_fn(|cx| Pin::new(&mut stream).poll_next(cx)).await;
            let Some(Ok(message)) = next else {
                // Gone with the bus.
                return poll_fn(|_| Poll::Pending).await;
            };
            if message.message_type() == Type::MethodCall && !self.world.borrow().hang {
                drop(self.answer(&message).await);
            }
        }
    }

    fn properties(&self, interface: &str) -> HashMap<&'static str, Variant<'static>> {
        let world = self.world.borrow();
        let odd = |value: Variant<'static>| {
            if world.odd {
                Variant::from(7u64)
            } else {
                value
            }
        };
        let mut all = HashMap::new();
        if interface == ROOT {
            all.insert("Identity", odd(Variant::from(world.identity.clone())));
            return all;
        }
        let mut metadata: HashMap<String, Variant<'static>> = HashMap::new();
        metadata.insert(
            "xesam:title".to_owned(),
            odd(Variant::from(world.title.clone())),
        );
        metadata.insert(
            "xesam:artist".to_owned(),
            odd(Variant::from(world.artists.clone())),
        );
        metadata.insert(
            "xesam:album".to_owned(),
            odd(Variant::from(world.album.clone())),
        );
        all.insert("Metadata", odd(Variant::from(metadata)));
        all.insert("PlaybackStatus", odd(Variant::from(world.status.clone())));
        let names = [
            "CanControl",
            "CanPlay",
            "CanPause",
            "CanGoNext",
            "CanGoPrevious",
        ];
        for (name, can) in names.into_iter().zip(world.can) {
            all.insert(name, odd(Variant::from(can)));
        }
        all.insert("Position", Variant::from(12_000_000i64));
        all
    }

    async fn answer(&self, message: &Message) -> zbus::Result<()> {
        let header = message.header();
        let member = header.member().map(|m| m.as_str()).unwrap_or_default();
        let interface = header.interface().map(|i| i.as_str()).unwrap_or_default();
        match (interface, member) {
            (PROPERTIES, "GetAll") => {
                let of: String = message.body().deserialize()?;
                if of == PLAYER {
                    self.world.borrow_mut().reads += 1;
                    let rename = self.world.borrow_mut().rename.take();
                    if let Some(name) = rename {
                        self.world.borrow_mut().identity = name;
                        self.changed(ROOT, &["Identity"]).await?;
                    }
                }
                let all = self.properties(&of);
                self.connection.reply(&header, &all).await
            }
            (PLAYER, method) => {
                self.world.borrow_mut().asked.push(method.to_owned());
                self.connection.reply(&header, &()).await?;
                let status = match method {
                    "Play" => "Playing",
                    "Pause" => "Paused",
                    _ => return Ok(()),
                };
                self.command(&format!("status {status}")).await
            }
            _ => {
                let name = "org.freedesktop.DBus.Error.UnknownMethod";
                self.connection.reply_error(&header, name, &"no").await
            }
        }
    }

    async fn changed(&self, interface: &str, names: &[&str]) -> zbus::Result<()> {
        let mut all = self.properties(interface);
        all.retain(|name, _| names.contains(name));
        let invalidated: Vec<&str> = Vec::new();
        let body = (interface, all, invalidated);
        self.connection
            .emit_signal(None::<&str>, PATH, PROPERTIES, "PropertiesChanged", &body)
            .await
    }

    /// Does what one line says.
    pub async fn command(&self, line: &str) -> zbus::Result<()> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let changed: &[&str] = match word {
            "status" => {
                self.world.borrow_mut().status = rest.to_owned();
                &["PlaybackStatus"]
            }
            "title" | "album" | "artist" => {
                let mut world = self.world.borrow_mut();
                match word {
                    "title" => world.title = rest.to_owned(),
                    "album" => world.album = rest.to_owned(),
                    _ => world.artists = rest.split(", ").map(str::to_owned).collect(),
                }
                &["Metadata"]
            }
            "rename-on-read" => {
                self.world.borrow_mut().rename = Some(rest.to_owned());
                return Ok(());
            }
            "identity" => {
                self.world.borrow_mut().identity = rest.to_owned();
                return self.changed(ROOT, &["Identity"]).await;
            }
            "can" => {
                let mut world = self.world.borrow_mut();
                for (key, value) in rest.split_whitespace().filter_map(|w| w.split_once('=')) {
                    let keys = ["control", "play", "pause", "next", "previous"];
                    if let Some(at) = keys.iter().position(|k| *k == key) {
                        world.can[at] = value == "1";
                    }
                }
                &["CanPlay", "CanPause", "CanGoNext", "CanGoPrevious"]
            }
            "odd" => {
                self.world.borrow_mut().odd = true;
                &["PlaybackStatus", "Metadata", "CanPlay"]
            }
            "huge" => {
                let mut world = self.world.borrow_mut();
                let long = "x\u{202e}\u{7}\n".repeat(100_000);
                world.title = long.clone();
                world.album = long.clone();
                world.artists = vec![long; 20];
                &["Metadata"]
            }
            "flood" => {
                for _ in 0..rest.parse().unwrap_or(0) {
                    self.changed(PLAYER, &["PlaybackStatus", "Metadata"])
                        .await?;
                }
                return Ok(());
            }
            "noise" => {
                self.connection
                    .emit_signal(None::<&str>, PATH, PROPERTIES, "PropertiesChanged", &42u32)
                    .await?;
                let body = (PLAYER, HashMap::<&str, Variant<'_>>::new(), ["Rate"]);
                self.connection
                    .emit_signal(None::<&str>, PATH, PROPERTIES, "PropertiesChanged", &body)
                    .await?;
                return Ok(());
            }
            "hang" => {
                self.world.borrow_mut().hang = rest == "on";
                return Ok(());
            }
            "also" => {
                let name = format!("{PREFIX}{rest}");
                self.connection.request_name(name.as_str()).await?;
                return Ok(());
            }
            "vanish" => {
                self.connection.release_name(self.name.as_str()).await?;
                return Ok(());
            }
            "appear" => return self.appear().await,
            _ => return Ok(()),
        };
        self.changed(PLAYER, changed).await
    }
}
