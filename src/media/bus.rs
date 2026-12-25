//! The connection to the session bus: one future, polled by the bar's loop. A signal about
//! something shown marks its player, which is then read whole. No call is awaited once the loop
//! runs: each is a job next to the message stream, so that a player that does not answer delays
//! only itself.

use std::cell::RefCell;
use std::collections::HashMap;
use std::convert::Infallible;
use std::future::{Future, poll_fn};
use std::num::NonZeroUsize;
use std::pin::Pin;
use std::rc::Rc;
use std::task::Poll;
use std::time::{Duration, Instant};

use zbus::export::futures_core::Stream;
use zbus::message::{Flags, Type};
use zbus::wire::{OwnedVariant, Variant};
use zbus::{Connection, Message, MessageStream, connection};
use zruntime::{Runtime, Shared};

use super::{Action, MAX_IDENTITY, MAX_TEXT, PREFIX, Player, State, Status, choose, wanted};
use crate::tooltip;

const PATH: &str = "/org/mpris/MediaPlayer2";
const ROOT_INTERFACE: &str = "org.mpris.MediaPlayer2";
const PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
/// Further players are not looked at.
const MAX_PLAYERS: usize = 16;
/// Of `xesam:artist`.
const MAX_ARTISTS: usize = 8;
/// Calls in flight beyond this many drop further actions.
const MAX_JOBS: usize = 64;
/// Messages that may wait while one is handled.
const QUEUE: usize = 512;
/// Handled in a row before the rest of the bar has its turn.
const BURST: usize = 64;
/// Reads that fail this often wait for the player to say something.
const MAX_FAILURES: u8 = 3;
/// The properties whose changes show.
const RELEVANT: [&str; 7] = [
    "PlaybackStatus",
    "Metadata",
    "CanPlay",
    "CanPause",
    "CanGoNext",
    "CanGoPrevious",
    "Identity",
];

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// How long a call may take.
    pub call: Duration,
    /// The delay before the first reconnect, which doubles up to `longest`.
    pub first: Duration,
    pub longest: Duration,
    /// A connection that worked for this long was good: the next delay is the first again.
    pub settled: Duration,
    /// The least time between two reads of a player, so that a flood costs little.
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

/// Watches the players, and connects again when the bus goes.
pub(super) async fn run(
    runtime: Runtime<Shared>,
    address: String,
    exclude: Vec<String>,
    timing: Timing,
    state: Rc<RefCell<State>>,
) {
    let mut delay = timing.first;
    let mut said = false;
    let mut ids = 0;
    loop {
        let since = Instant::now();
        let Err(error) = serve(&runtime, &address, &exclude, timing, &state, &mut ids).await;
        {
            let mut state = state.borrow_mut();
            state.changed |= state.shown.take().is_some();
            state.commands.clear();
        }
        if since.elapsed() >= timing.settled {
            delay = timing.first;
            said = false;
        }
        if !said {
            eprintln!("specbar: session bus: {error}; running without media");
            said = true;
        }
        runtime.sleep(delay).await;
        delay = (delay * 2).min(timing.longest);
    }
}

type Job = Pin<Box<dyn Future<Output = Done>>>;

enum Done {
    Nothing,
    /// The owner of a name, or none if it has gone.
    Resolved(u64, Option<String>),
    Read(u64, Option<Box<Player>>),
}

enum Event {
    Message(Box<Message>),
    Lost(String),
    Done(Done),
    Command(u64, Action),
}

/// A bus name that is a player's.
struct Entry {
    id: u64,
    name: String,
    owner: Option<String>,
    /// Once read.
    player: Option<Player>,
    /// Its name for itself, once read and until it says it changed.
    identity: Option<String>,
    /// It said so while being read: what that read found may be the old one.
    renamed: bool,
    reading: bool,
    /// Changed while being read, or not read at all yet: see [`Session::read_new`].
    stale: bool,
    failures: u8,
}

struct Session<'a> {
    runtime: &'a Runtime<Shared>,
    connection: Connection,
    timing: Timing,
    exclude: &'a [String],
    state: &'a RefCell<State>,
    /// The last player id given out.
    ids: &'a mut u64,
    /// The last value of [`Player::used`].
    used: u64,
    entries: Vec<Entry>,
    jobs: Vec<Job>,
    full: bool,
}

fn failure(what: &str) -> zbus::Error {
    zbus::Error::Failure(what.to_owned())
}

/// A call to the bus daemon.
async fn bus<B>(connection: &Connection, method: &str, body: &B) -> zbus::Result<Message>
where
    B: serde::Serialize + zbus::wire::DynamicType,
{
    connection
        .call_method(Some(DBUS), DBUS_PATH, Some(DBUS), method, body)
        .await
}

/// One connection, until it is lost.
async fn serve(
    runtime: &Runtime<Shared>,
    address: &str,
    exclude: &[String],
    timing: Timing,
    state: &RefCell<State>,
    ids: &mut u64,
) -> Result<Infallible, zbus::Error> {
    let build = connection::Builder::address(address)
        .method_timeout(timing.call)
        .build();
    let connection = runtime
        .timeout(timing.call, build)
        .await
        .map_err(|_| failure("no answer"))??;
    let mut stream = MessageStream::from(&connection);
    stream.set_max_queued(NonZeroUsize::new(QUEUE).unwrap_or(NonZeroUsize::MIN));

    let rules = [
        format!(
            "type='signal',sender='{DBUS}',interface='{DBUS}',member='NameOwnerChanged',arg0namespace='{ROOT_INTERFACE}'"
        ),
        format!("type='signal',interface='{PROPERTIES}',member='PropertiesChanged',path='{PATH}'"),
    ];
    for rule in &rules {
        bus(&connection, "AddMatch", &rule.as_str()).await?;
    }
    let reply = bus(&connection, "ListNames", &()).await?;
    let mut names: Vec<String> = reply.body().deserialize()?;
    names.retain(|name| wanted(name, exclude));
    names.sort();

    let mut session = Session {
        runtime,
        connection,
        timing,
        exclude,
        state,
        ids,
        used: 0,
        entries: Vec::new(),
        jobs: Vec::new(),
        full: false,
    };
    for name in names {
        session.add(name, None);
    }

    let mut burst = 0;
    loop {
        let event = poll_fn(|cx| {
            // A flood must leave the rest of the loop its turn.
            if burst >= BURST {
                burst = 0;
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
            // The stream first: it must be drained for replies to arrive.
            if let Poll::Ready(message) = Pin::new(&mut stream).poll_next(cx) {
                burst += 1;
                return Poll::Ready(match message {
                    Some(Ok(message)) => Event::Message(Box::new(message)),
                    Some(Err(error)) => Event::Lost(error.to_string()),
                    None => Event::Lost("connection closed".to_owned()),
                });
            }
            {
                let mut state = state.borrow_mut();
                if let Some((id, action)) = state.commands.pop_front() {
                    return Poll::Ready(Event::Command(id, action));
                }
                state.waker = Some(cx.waker().clone());
            }
            for index in 0..session.jobs.len() {
                if let Poll::Ready(done) = session.jobs[index].as_mut().poll(cx) {
                    drop(session.jobs.remove(index));
                    return Poll::Ready(Event::Done(done));
                }
            }
            burst = 0;
            Poll::Pending
        })
        .await;

        match event {
            Event::Lost(why) => return Err(failure(&why)),
            Event::Message(message) => session.message(&message),
            Event::Done(done) => session.done(done),
            Event::Command(id, action) => session.command(id, action),
        }
        session.publish();
    }
}

impl Session<'_> {
    /// A name that is a player's has appeared, with this owner if it is known.
    fn add(&mut self, name: String, owner: Option<String>) {
        if self.entries.len() >= MAX_PLAYERS {
            if !std::mem::replace(&mut self.full, true) {
                eprintln!("specbar: media: too many players; some are not shown");
            }
            return;
        }
        *self.ids += 1;
        let id = *self.ids;
        self.entries.push(Entry {
            id,
            name: name.clone(),
            owner: None,
            player: None,
            identity: None,
            renamed: false,
            reading: false,
            stale: true,
            failures: 0,
        });
        match owner {
            Some(owner) => self.resolved(id, owner),
            None => {
                let connection = self.connection.clone();
                self.jobs.push(Box::pin(async move {
                    let reply = bus(&connection, "GetNameOwner", &name.as_str()).await;
                    let owner = reply
                        .ok()
                        .and_then(|r| r.body().deserialize::<String>().ok());
                    Done::Resolved(id, owner)
                }));
            }
        }
    }

    fn entry(&mut self, id: u64) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    /// Of the names of one connection, the one that stands for it.
    fn primary(&self, owner: &str) -> Option<u64> {
        let of_owner = |e: &&Entry| e.owner.as_deref() == Some(owner);
        self.entries.iter().filter(of_owner).map(|e| e.id).min()
    }

    fn resolved(&mut self, id: u64, owner: String) {
        let Some(entry) = self.entry(id) else {
            return;
        };
        entry.owner = Some(owner);
        self.read_new();
    }

    /// Reads the players not read yet. While the owner of a name is unknown none is: it could be
    /// another name of a listed player, which would then be shown twice, once out of date.
    /// Another name of one that is listed waits, in case that one goes.
    fn read_new(&mut self) {
        if self.entries.iter().any(|e| e.owner.is_none()) {
            return;
        }
        let new = |e: &&Entry| {
            e.stale && !e.reading && e.owner.as_deref().and_then(|o| self.primary(o)) == Some(e.id)
        };
        let ids: Vec<u64> = self.entries.iter().filter(new).map(|e| e.id).collect();
        for id in ids {
            self.read(id, Duration::ZERO);
        }
    }

    fn remove(&mut self, id: u64) {
        let Some(index) = self.entries.iter().position(|e| e.id == id) else {
            return;
        };
        self.entries.remove(index);
        self.read_new();
    }

    /// Reads a player after `delay`; one read per player at a time.
    fn read(&mut self, id: u64, delay: Duration) {
        let connection = self.connection.clone();
        let runtime = self.runtime.clone();
        let Some(entry) = self.entry(id) else {
            return;
        };
        let Some(owner) = entry.owner.clone() else {
            return;
        };
        if std::mem::replace(&mut entry.reading, true) {
            entry.stale = true;
            return;
        }
        entry.stale = false;
        entry.renamed = false;
        let identity = entry.identity.clone();
        let fallback = entry
            .name
            .strip_prefix(PREFIX)
            .unwrap_or_default()
            .to_owned();
        self.jobs.push(Box::pin(async move {
            if !delay.is_zero() {
                runtime.sleep(delay).await;
            }
            let player = read(&connection, &owner, identity, &fallback).await;
            Done::Read(id, player.map(Box::new))
        }));
    }

    fn done(&mut self, done: Done) {
        match done {
            Done::Nothing => {}
            Done::Resolved(id, Some(owner)) => self.resolved(id, owner),
            Done::Resolved(id, None) => self.remove(id),
            Done::Read(id, player) => {
                let (reread, first) = (self.timing.reread, self.timing.first);
                let next_use = self.used + 1;
                let mut used = false;
                let Some(entry) = self.entry(id) else {
                    return;
                };
                entry.reading = false;
                let mut again = entry.stale.then_some(reread);
                match player {
                    Some(mut player) => {
                        let playing = player.status == Status::Playing;
                        let was = entry.player.as_ref().map(|p| p.status == Status::Playing);
                        let turned = was.map_or(playing, |was| was != playing);
                        player.id = id;
                        player.used = entry.player.as_ref().map_or(0, |p| p.used);
                        if turned {
                            player.used = next_use;
                            used = true;
                        }
                        entry.identity = (!entry.renamed).then(|| player.identity.clone());
                        entry.player = Some(*player);
                        entry.failures = 0;
                    }
                    // Perhaps not ready yet.
                    None if entry.player.is_none() && entry.failures < MAX_FAILURES => {
                        entry.failures += 1;
                        again = Some(first * u32::from(entry.failures));
                    }
                    None => {}
                }
                if used {
                    self.used = next_use;
                }
                if let Some(delay) = again {
                    self.read(id, delay);
                }
            }
        }
    }

    fn message(&mut self, message: &Message) {
        if message.message_type() != Type::Signal {
            return;
        }
        let header = message.header();
        let (Some(sender), Some(interface), Some(member)) = (
            header.sender().map(|s| s.as_str()),
            header.interface().map(|i| i.as_str()),
            header.member().map(|m| m.as_str()),
        ) else {
            return;
        };
        if (sender, interface, member) == (DBUS, DBUS, "NameOwnerChanged") {
            let body = message.body();
            let Ok((name, _, new)) = body.deserialize::<(&str, &str, &str)>() else {
                return;
            };
            if !wanted(name, self.exclude) {
                return;
            }
            // A new owner is a new player.
            let old = self.entries.iter().find(|e| e.name == name).map(|e| e.id);
            if let Some(id) = old {
                self.remove(id);
            }
            if !new.is_empty() {
                self.add(name.to_owned(), Some(new.to_owned()));
            }
            return;
        }
        if (interface, member) != (PROPERTIES, "PropertiesChanged")
            || header.path().map(|p| p.as_str()) != Some(PATH)
        {
            return;
        }
        let Some(id) = self.primary(sender) else {
            return;
        };
        let reread = self.timing.reread;
        let body = message.body();
        let Ok((of, changed, gone)) =
            body.deserialize::<(&str, HashMap<String, OwnedVariant>, Vec<String>)>()
        else {
            return;
        };
        let relevant = |name: &str| RELEVANT.contains(&name);
        if !(changed.keys().any(|k| relevant(k)) || gone.iter().any(|k| relevant(k))) {
            return;
        }
        if let Some(entry) = self.entry(id) {
            entry.failures = 0;
            if of == ROOT_INTERFACE {
                entry.identity = None;
                entry.renamed = entry.reading;
            }
        }
        self.read(id, reread);
    }

    fn command(&mut self, id: u64, action: Action) {
        if self.jobs.len() >= MAX_JOBS {
            return;
        }
        let Some(entry) = self.entries.iter().find(|e| e.id == id) else {
            return;
        };
        let (Some(owner), Some(player)) = (entry.owner.clone(), &entry.player) else {
            return;
        };
        let Some(method) = player.method(action) else {
            return;
        };
        let connection = self.connection.clone();
        self.jobs.push(Box::pin(async move {
            // No reply is waited for: what happens is told by signals.
            let message = Message::method_call(PATH, method)
                .destination(owner.as_str())
                .interface(PLAYER_INTERFACE)
                .with_flags(Flags::NO_REPLY_EXPECTED)
                .build(&());
            if let Ok(message) = message {
                drop(connection.send(&message).await);
            }
            Done::Nothing
        }));
    }

    /// Hands the player that is shown to the bar, if it differs.
    fn publish(&self) {
        let shown = choose(self.entries.iter().filter_map(|e| e.player.as_ref())).cloned();
        let mut state = self.state.borrow_mut();
        if state.shown != shown {
            state.shown = shown;
            state.changed = true;
        }
    }
}

/// The value inside any number of variants.
fn inner<'a, 'b>(mut value: &'a Variant<'b>) -> &'a Variant<'b> {
    while let Variant::Variant(boxed) = value {
        value = boxed;
    }
    value
}

/// One line of bounded text without control characters.
fn clean(text: &str, max: usize) -> String {
    let line = tooltip::one_line(text, max);
    tooltip::prepare(&line).map_or_else(String::new, |(text, _)| text)
}

fn text(value: Option<&Variant<'_>>, max: usize) -> String {
    match value.map(inner) {
        Some(Variant::Str(text)) => clean(text.as_str(), max),
        _ => String::new(),
    }
}

/// Title, artists and album of `Metadata`; what is missing or of another type is empty.
fn metadata(value: Option<&Variant<'_>>) -> [String; 3] {
    let mut found: [String; 3] = Default::default();
    let Some(Variant::Dict(entries)) = value.map(inner) else {
        return found;
    };
    for (key, value) in entries.iter() {
        let Variant::Str(key) = inner(key) else {
            continue;
        };
        match key.as_str() {
            "xesam:title" => found[0] = text(Some(value), MAX_TEXT),
            "xesam:album" => found[2] = text(Some(value), MAX_TEXT),
            "xesam:artist" => {
                if let Variant::Array(all) = inner(value) {
                    let names: Vec<String> = all
                        .inner()
                        .iter()
                        .take(MAX_ARTISTS)
                        .map(|name| text(Some(name), MAX_TEXT))
                        .filter(|name| !name.is_empty())
                        .collect();
                    found[1] = clean(&names.join(", "), MAX_TEXT);
                }
            }
            _ => {}
        }
    }
    found
}

/// Everything of a player; `None` if it does not say.
async fn read(
    connection: &Connection,
    to: &str,
    identity: Option<String>,
    fallback: &str,
) -> Option<Player> {
    let all = async |interface: &str| {
        let reply = connection
            .call_method(Some(to), PATH, Some(PROPERTIES), "GetAll", &interface)
            .await?;
        reply.body().deserialize::<HashMap<String, OwnedVariant>>()
    };
    let identity = match identity {
        Some(identity) => identity,
        None => {
            let said = match all(ROOT_INTERFACE).await {
                Ok(root) => text(root.get("Identity").map(|v| &**v), MAX_IDENTITY),
                // No answer in time: not another call.
                Err(zbus::Error::InputOutput(_)) => return None,
                Err(_) => String::new(),
            };
            if said.is_empty() {
                clean(fallback, MAX_IDENTITY)
            } else {
                said
            }
        }
    };
    let properties = all(PLAYER_INTERFACE).await.ok()?;
    let value = |name: &str| properties.get(name).map(|v| &**v);
    let can = |name| matches!(value(name).map(inner), Some(Variant::Bool(true)));
    let status = match value("PlaybackStatus").map(inner) {
        Some(Variant::Str(s)) if s.as_str() == "Playing" => Status::Playing,
        Some(Variant::Str(s)) if s.as_str() == "Paused" => Status::Paused,
        _ => Status::Stopped,
    };
    let [title, artist, album] = metadata(value("Metadata"));
    Some(Player {
        id: 0,
        identity,
        status,
        title,
        artist,
        album,
        can_control: can("CanControl"),
        can_play: can("CanPlay"),
        can_pause: can("CanPause"),
        can_next: can("CanGoNext"),
        can_previous: can("CanGoPrevious"),
        used: 0,
    })
}
