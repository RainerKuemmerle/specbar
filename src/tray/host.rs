//! The connection to the session bus: the watcher while nobody else is, a host always. One
//! future, polled by the bar's loop. No call is awaited once the items come: each is a job next to
//! the message stream, so that an application that does not answer delays only itself.

use std::cell::RefCell;
use std::convert::Infallible;
use std::future::{Future, poll_fn};
use std::num::NonZeroUsize;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::{Duration, Instant};

use zbus::export::futures_core::Stream;
use zbus::message::{Flags, Type};
use zbus::wire::{Variant, as_variant};
use zbus::{Connection, Message, MessageStream, connection};
use zruntime::{Runtime, Shared};

use super::menu::{Layout, MAX_DEPTH};
use super::props::{self, Unreadable};
use super::watcher::{self, Address, Registry, Watcher};
use super::{Command, Item, MenuEvent, Notice, Props, State, Status, sort};

const ITEM_INTERFACE: &str = "org.kde.StatusNotifierItem";
const MENU_INTERFACE: &str = "com.canonical.dbusmenu";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
/// Further items are refused.
const MAX_ITEMS: usize = 64;
/// Of one connection.
const MAX_PER_SENDER: usize = 16;
/// Calls in flight beyond this many drop further actions.
const MAX_JOBS: usize = 256;
/// Messages that may wait while one is handled.
const QUEUE: usize = 512;

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// How long a call may take.
    pub call: Duration,
    /// The delay before the first reconnect, which doubles up to `longest`.
    pub first: Duration,
    pub longest: Duration,
    /// A connection that worked for this long was good: the next delay is the first again.
    pub settled: Duration,
    /// How long a menu may take before nothing is opened.
    pub menu: Duration,
    /// The least time between two reads of an item, so that a flood costs little.
    pub reread: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            call: Duration::from_secs(5),
            first: Duration::from_millis(500),
            longest: Duration::from_secs(30),
            settled: Duration::from_secs(30),
            menu: Duration::from_secs(2),
            reread: Duration::from_millis(50),
        }
    }
}

/// Serves the tray, and connects again when the bus goes.
pub(super) async fn run(
    runtime: Runtime<Shared>,
    address: String,
    timing: Timing,
    state: Rc<RefCell<State>>,
) {
    let mut delay = timing.first;
    let mut said = false;
    let mut keys = 0;
    loop {
        let since = Instant::now();
        let Err(error) = serve(&runtime, &address, timing, &state, &mut keys).await;
        let was_present = {
            let mut state = state.borrow_mut();
            let was = std::mem::take(&mut state.present);
            state.changed |= was;
            state.items.clear();
            state.commands.clear();
            was
        };
        if since.elapsed() >= timing.settled {
            delay = timing.first;
            said = false;
        }
        if was_present || !said {
            eprintln!("specbar: session bus: {error}; running without a tray");
            said = true;
        }
        runtime.sleep(delay).await;
        delay = (delay * 2).min(timing.longest);
    }
}

type Job = Pin<Box<dyn Future<Output = Done>>>;

enum Done {
    Nothing,
    /// The owner of an item's bus name, or none if it has gone.
    Resolved(u64, Option<String>),
    Read(u64, Result<Box<Props>, Unreadable>),
    /// What another watcher, this owner, has registered.
    Listed(String, Vec<String>),
    Notice(Notice),
}

enum Event {
    Message(Box<Message>),
    Lost(String),
    Done(Done),
    Registered(Vec<(Address, String)>, bool),
    Command(Command),
}

struct Entry {
    key: u64,
    address: Address,
    /// The connection that registered it.
    sender: String,
    /// The connection that owns its bus name, once known.
    owner: Option<String>,
    props: Option<Props>,
    reading: bool,
    /// Changed while being read.
    stale: bool,
    failures: u8,
}

struct Session<'a> {
    runtime: &'a Runtime<Shared>,
    connection: Connection,
    timing: Timing,
    state: &'a RefCell<State>,
    keys: &'a mut u64,
    unique: String,
    host_name: String,
    /// Who owns the watcher's name.
    watcher: Option<String>,
    registry: Arc<Mutex<Registry>>,
    entries: Vec<Entry>,
    jobs: Vec<Job>,
    full: bool,
    /// The match rule for the signals of an open menu, with its item.
    watched: Option<(u64, String)>,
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

async fn owner(connection: &Connection, name: &str) -> Option<String> {
    let reply = bus(connection, "GetNameOwner", &name).await.ok()?;
    reply.body().deserialize::<String>().ok()
}

/// Which changes of ownership are wanted: only of this name, so that others wake nobody.
fn owner_rule(name: &str) -> String {
    format!(
        "type='signal',sender='{DBUS}',interface='{DBUS}',member='NameOwnerChanged',arg0='{name}'"
    )
}

fn provide_token(to: &str, path: &str, token: &str) -> zbus::Result<Message> {
    Message::method_call(path, "ProvideXdgActivationToken")
        .destination(to)
        .interface(ITEM_INTERFACE)
        .with_flags(Flags::NO_REPLY_EXPECTED)
        .build(&token)
}

/// The error of a method that the item does not have.
fn unsupported(error: &zbus::Error) -> bool {
    let name = match error {
        zbus::Error::MethodError(name, _, _) => name.as_str(),
        zbus::Error::FDO(error) => {
            return matches!(
                **error,
                zbus::fdo::Error::UnknownMethod(_)
                    | zbus::fdo::Error::UnknownInterface(_)
                    | zbus::fdo::Error::NotSupported(_)
            );
        }
        _ => return false,
    };
    ["UnknownMethod", "UnknownInterface", "NotSupported"]
        .iter()
        .any(|end| name.ends_with(end))
}

/// One connection, until it is lost.
async fn serve(
    runtime: &Runtime<Shared>,
    address: &str,
    timing: Timing,
    state: &RefCell<State>,
    keys: &mut u64,
) -> Result<Infallible, zbus::Error> {
    let registry = Arc::<Mutex<Registry>>::default();
    let build = connection::Builder::address(address)
        .method_timeout(timing.call)
        .serve_at(watcher::PATH, Watcher(Arc::clone(&registry)))
        .build();
    let connection = runtime
        .timeout(timing.call, build)
        .await
        .map_err(|_| failure("no answer"))??;
    let mut stream = MessageStream::from(&connection);
    stream.set_max_queued(NonZeroUsize::new(QUEUE).unwrap_or(NonZeroUsize::MIN));
    let unique = connection
        .unique_name()
        .ok_or_else(|| failure("not a message bus"))?
        .to_string();

    let rules = [
        owner_rule(watcher::NAME),
        format!("type='signal',interface='{}'", watcher::NAME),
        format!("type='signal',interface='{ITEM_INTERFACE}'"),
        format!(
            "type='signal',interface='{PROPERTIES}',member='PropertiesChanged',arg0='{ITEM_INTERFACE}'"
        ),
    ];
    for rule in &rules {
        bus(&connection, "AddMatch", &rule.as_str()).await?;
    }
    let host_name = format!("org.kde.StatusNotifierHost-{}", std::process::id());
    bus(&connection, "RequestName", &(host_name.as_str(), 0u32)).await?;
    // Without flags: if the name is taken, the bus hands it over once its owner goes.
    bus(&connection, "RequestName", &(watcher::NAME, 0u32)).await?;

    let mut session = Session {
        runtime,
        timing,
        state,
        keys,
        unique,
        host_name,
        watcher: None,
        registry,
        entries: Vec::new(),
        jobs: Vec::new(),
        full: false,
        watched: None,
        connection,
    };
    let current = owner(&session.connection, watcher::NAME).await;
    session.watcher_is(current);
    {
        let mut state = state.borrow_mut();
        state.present = true;
        state.changed = true;
    }

    loop {
        let event = poll_fn(|cx| {
            // The stream first: it must be drained for replies to arrive.
            if let Poll::Ready(message) = Pin::new(&mut stream).poll_next(cx) {
                return Poll::Ready(match message {
                    Some(Ok(message)) => Event::Message(Box::new(message)),
                    Some(Err(error)) => Event::Lost(error.to_string()),
                    None => Event::Lost("connection closed".to_owned()),
                });
            }
            if let Ok(mut registry) = session.registry.lock()
                && let Poll::Ready((items, host)) = registry.poll(cx)
            {
                return Poll::Ready(Event::Registered(items, host));
            }
            {
                let mut state = state.borrow_mut();
                if let Some(command) = state.commands.pop_front() {
                    return Poll::Ready(Event::Command(command));
                }
                state.waker = Some(cx.waker().clone());
            }
            for index in 0..session.jobs.len() {
                if let Poll::Ready(done) = session.jobs[index].as_mut().poll(cx) {
                    drop(session.jobs.remove(index));
                    return Poll::Ready(Event::Done(done));
                }
            }
            Poll::Pending
        })
        .await;

        match event {
            Event::Lost(why) => return Err(failure(&why)),
            Event::Message(message) => session.message(&message),
            Event::Done(done) => session.done(done),
            Event::Registered(items, host) => {
                if host {
                    session.announce("StatusNotifierHostRegistered", None);
                }
                for (address, sender) in items {
                    session.add(address, sender);
                }
            }
            Event::Command(command) => session.command(command),
        }
        session.publish();
    }
}

impl Session<'_> {
    fn is_watcher(&self) -> bool {
        self.watcher.as_deref() == Some(self.unique.as_str())
    }

    fn job(&mut self, job: impl Future<Output = Done> + 'static) {
        self.jobs.push(Box::pin(job));
    }

    /// A signal of the watcher, while we are it.
    fn announce(&mut self, signal: &'static str, service: Option<String>) {
        if !self.is_watcher() {
            return;
        }
        let connection = self.connection.clone();
        self.job(async move {
            let destination = None::<&str>;
            let (path, name) = (watcher::PATH, watcher::NAME);
            let sent = match service {
                Some(service) => {
                    connection
                        .emit_signal(destination, path, name, signal, &service)
                        .await
                }
                None => {
                    connection
                        .emit_signal(destination, path, name, signal, &())
                        .await
                }
            };
            drop(sent);
            Done::Nothing
        });
    }

    /// The watcher's name has a new owner, or none.
    fn watcher_is(&mut self, owner: Option<String>) {
        if owner == self.watcher {
            return;
        }
        self.watcher = owner;
        match self.watcher.clone() {
            Some(owner) if owner == self.unique => {
                self.announce("StatusNotifierHostRegistered", None);
            }
            Some(owner) => {
                let connection = self.connection.clone();
                let host = self.host_name.clone();
                self.job(async move {
                    let (path, name) = (watcher::PATH, watcher::NAME);
                    let registered = connection
                        .call_method(
                            Some(owner.as_str()),
                            path,
                            Some(name),
                            "RegisterStatusNotifierHost",
                            &host,
                        )
                        .await;
                    drop(registered);
                    let body = (name, "RegisteredStatusNotifierItems");
                    let reply = connection
                        .call_method(Some(owner.as_str()), path, Some(PROPERTIES), "Get", &body)
                        .await;
                    let items = reply.ok().and_then(|reply| {
                        let body = reply.body();
                        let value: as_variant::Deserialize<'_, Vec<String>> =
                            body.deserialize().ok()?;
                        Some(value.0)
                    });
                    Done::Listed(owner, items.unwrap_or_default())
                });
            }
            None => {}
        }
    }

    fn add(&mut self, address: Address, sender: String) {
        if let Some(known) = self.entries.iter().find(|e| e.address == address) {
            // Registered again: perhaps something changed.
            let key = known.key;
            self.read(key, self.timing.reread);
            return;
        }
        let of_sender = self.entries.iter().filter(|e| e.sender == sender).count();
        if self.entries.len() >= MAX_ITEMS || of_sender >= MAX_PER_SENDER {
            if !std::mem::replace(&mut self.full, true) {
                eprintln!("specbar: tray: too many items; some are not shown");
            }
            return;
        }
        *self.keys += 1;
        let key = *self.keys;
        let service = address.service();
        let connection = self.connection.clone();
        let name = address.bus.clone();
        self.job(async move {
            // Watched before asked, so that it cannot go unnoticed.
            let watched = bus(&connection, "AddMatch", &owner_rule(&name).as_str()).await;
            let owner = match watched {
                Ok(_) => owner(&connection, &name).await,
                Err(_) => None,
            };
            Done::Resolved(key, owner)
        });
        self.entries.push(Entry {
            key,
            address,
            sender,
            owner: None,
            props: None,
            reading: false,
            stale: false,
            failures: 0,
        });
        self.list();
        self.announce("StatusNotifierItemRegistered", Some(service));
    }

    fn remove(&mut self, key: u64) {
        let Some(index) = self.entries.iter().position(|e| e.key == key) else {
            return;
        };
        let entry = self.entries.remove(index);
        let connection = self.connection.clone();
        let rule = owner_rule(&entry.address.bus);
        self.job(async move {
            drop(bus(&connection, "RemoveMatch", &rule.as_str()).await);
            Done::Nothing
        });
        self.list();
        self.announce(
            "StatusNotifierItemUnregistered",
            Some(entry.address.service()),
        );
    }

    fn remove_where(&mut self, gone: impl Fn(&Entry) -> bool) {
        let keys: Vec<u64> = self
            .entries
            .iter()
            .filter(|e| gone(e))
            .map(|e| e.key)
            .collect();
        for key in keys {
            self.remove(key);
        }
    }

    /// What the watcher's property answers.
    fn list(&mut self) {
        if let Ok(mut registry) = self.registry.lock() {
            registry.items = self.entries.iter().map(|e| e.address.service()).collect();
        }
    }

    /// Reads the properties after `delay`; one read per item at a time.
    fn read(&mut self, key: u64, delay: Duration) {
        let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) else {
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
        let path = entry.address.path.clone();
        let connection = self.connection.clone();
        let runtime = self.runtime.clone();
        self.job(async move {
            if !delay.is_zero() {
                runtime.sleep(delay).await;
            }
            let read = props::read(&connection, &owner, &path).await;
            Done::Read(key, read.map(Box::new))
        });
    }

    fn done(&mut self, done: Done) {
        match done {
            Done::Nothing => {}
            Done::Resolved(key, None) => self.remove(key),
            Done::Resolved(key, Some(owner)) => {
                let Some(path) = self
                    .entries
                    .iter()
                    .find(|e| e.key == key)
                    .map(|e| e.address.path.clone())
                else {
                    return;
                };
                // The same object under another of its names.
                let twice = self.entries.iter().any(|e| {
                    e.key != key && e.address.path == path && e.owner.as_ref() == Some(&owner)
                });
                if twice {
                    return self.remove(key);
                }
                if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
                    entry.owner = Some(owner);
                }
                self.read(key, Duration::ZERO);
            }
            Done::Read(key, result) => {
                let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) else {
                    return;
                };
                entry.reading = false;
                let mut again = entry.stale.then_some(self.timing.reread);
                match result {
                    Ok(props) => {
                        entry.props = Some(*props);
                        entry.failures = 0;
                    }
                    // Perhaps registered before it was ready.
                    Err(Unreadable) if entry.props.is_none() && entry.failures < 3 => {
                        entry.failures += 1;
                        again = Some(self.timing.first * u32::from(entry.failures));
                    }
                    Err(Unreadable) => {}
                }
                if let Some(delay) = again {
                    self.read(key, delay);
                }
            }
            Done::Listed(owner, items) => {
                if self.watcher.as_ref() != Some(&owner) {
                    return;
                }
                for service in items.iter().take(2 * MAX_ITEMS) {
                    if let Some(address) = Address::parse(service, None) {
                        let sender = address.bus.clone();
                        self.add(address, sender);
                    }
                }
            }
            Done::Notice(notice) => self.notify(notice),
        }
    }

    fn notify(&mut self, notice: Notice) {
        let mut state = self.state.borrow_mut();
        // A menu that changes without end is told once until the bar has looked.
        if state.notices.len() < MAX_PER_SENDER && !state.notices.contains(&notice) {
            state.notices.push(notice);
        }
    }

    /// The owner of an item and its menu's path.
    fn menu_of(&self, key: u64) -> Option<(String, String)> {
        let entry = self.entries.iter().find(|e| e.key == key)?;
        let menu = &entry.props.as_ref()?.menu;
        (!menu.is_empty()).then(|| (entry.owner.clone().unwrap_or_default(), menu.clone()))
    }

    fn menu_changed(&mut self, sender: &str, path: &str) {
        let Some((key, _)) = self.watched else {
            return;
        };
        if self
            .menu_of(key)
            .is_some_and(|(owner, menu)| owner == sender && menu == path)
        {
            self.notify(Notice::MenuChanged { key });
        }
    }

    fn open_menu(&mut self, key: u64, id: i32, changed: bool) {
        let Some((owner, path)) = self.menu_of(key) else {
            let entry = None;
            return self.notify(Notice::Menu { key, id, entry });
        };
        let connection = self.connection.clone();
        let runtime = self.runtime.clone();
        let patience = self.timing.menu;
        let pause = changed.then_some(self.timing.reread);
        self.job(async move {
            if let Some(pause) = pause {
                runtime.sleep(pause).await;
            }
            let read = async {
                let to = Some(owner.as_str());
                let at = path.as_str();
                let interface = Some(MENU_INTERFACE);
                // Some fill their menu only when asked. An error says nothing about the layout.
                if !changed {
                    drop(
                        connection
                            .call_method(to, at, interface, "AboutToShow", &id)
                            .await,
                    );
                }
                let all: &[&str] = &[];
                let body = (id, MAX_DEPTH as i32, all);
                let reply = connection
                    .call_method(to, at, interface, "GetLayout", &body)
                    .await
                    .ok()?;
                let body = reply.body();
                let (_, layout) = body.deserialize::<(u32, Layout)>().ok()?;
                Some(Rc::new(layout.entry()))
            };
            let entry = runtime.timeout(patience, read).await.ok().flatten();
            Done::Notice(Notice::Menu { key, id, entry })
        });
    }

    fn watch_menu(&mut self, key: u64, on: bool) {
        let rule = self.menu_of(key).filter(|_| on).map(|(owner, path)| {
            format!("type='signal',sender='{owner}',path='{path}',interface='{MENU_INTERFACE}'")
        });
        let old = std::mem::replace(&mut self.watched, rule.clone().map(|r| (key, r)));
        let connection = self.connection.clone();
        self.job(async move {
            if let Some((_, old)) = old {
                drop(bus(&connection, "RemoveMatch", &old.as_str()).await);
            }
            if let Some(rule) = rule {
                drop(bus(&connection, "AddMatch", &rule.as_str()).await);
            }
            Done::Nothing
        });
    }

    fn menu_event(&mut self, key: u64, id: i32, event: MenuEvent, token: Option<String>) {
        let Some((owner, path)) = self.menu_of(key) else {
            return;
        };
        let item = self.entries.iter().find(|e| e.key == key);
        let item_path = item.map(|e| e.address.path.clone()).unwrap_or_default();
        let connection = self.connection.clone();
        self.job(async move {
            // No replies are waited for, so that the events arrive in the order they happen.
            if let Some(token) = token
                && let Ok(message) = provide_token(&owner, &item_path, &token)
            {
                drop(connection.send(&message).await);
            }
            let name = match event {
                MenuEvent::Opened => "opened",
                MenuEvent::Closed => "closed",
                MenuEvent::Clicked => "clicked",
            };
            let message = Message::method_call(path.as_str(), "Event")
                .destination(owner.as_str())
                .interface(MENU_INTERFACE)
                .with_flags(Flags::NO_REPLY_EXPECTED)
                .build(&(id, name, Variant::from(0i32), 0u32));
            if let Ok(message) = message {
                drop(connection.send(&message).await);
            }
            Done::Nothing
        });
    }

    fn message(&mut self, message: &Message) {
        if message.message_type() != Type::Signal {
            return;
        }
        let header = message.header();
        let (Some(sender), Some(path), Some(interface), Some(member)) = (
            header.sender().map(|s| s.as_str()),
            header.path().map(|p| p.as_str()),
            header.interface().map(|i| i.as_str()),
            header.member().map(|m| m.as_str()),
        ) else {
            return;
        };
        match (interface, member) {
            (DBUS, "NameOwnerChanged") if sender == DBUS => {
                let body = message.body();
                let Ok((name, _, new)) = body.deserialize::<(&str, &str, &str)>() else {
                    return;
                };
                let new = (!new.is_empty()).then(|| new.to_owned());
                if name == watcher::NAME {
                    return self.watcher_is(new);
                }
                match new {
                    None => self.remove_where(|e| {
                        e.address.bus == name || e.owner.as_deref() == Some(name)
                    }),
                    Some(new) => {
                        let mut changed = Vec::new();
                        for entry in &mut self.entries {
                            if entry.address.bus == name
                                && entry.owner.as_ref().is_some_and(|o| *o != new)
                            {
                                entry.owner = Some(new.clone());
                                changed.push(entry.key);
                            }
                        }
                        for key in changed {
                            self.read(key, self.timing.reread);
                        }
                    }
                }
            }
            (watcher::NAME, _) if self.watcher.as_deref() == Some(sender) => {
                // Our own come back to us, and are known.
                if self.is_watcher() {
                    return;
                }
                let body = message.body();
                let Ok(service) = body.deserialize::<&str>() else {
                    return;
                };
                let Some(address) = Address::parse(service, None) else {
                    return;
                };
                match member {
                    "StatusNotifierItemRegistered" => {
                        let sender = address.bus.clone();
                        self.add(address, sender);
                    }
                    "StatusNotifierItemUnregistered" => {
                        self.remove_where(|e| e.address == address);
                    }
                    _ => {}
                }
            }
            (MENU_INTERFACE, "LayoutUpdated" | "ItemsPropertiesUpdated") => {
                self.menu_changed(sender, path);
            }
            (ITEM_INTERFACE, _) => self.changed(sender, path),
            // The match rule has named the interface; at worst it is read once more.
            (PROPERTIES, "PropertiesChanged") => self.changed(sender, path),
            _ => {}
        }
    }

    /// An item says that something of it changed.
    fn changed(&mut self, sender: &str, path: &str) {
        let key = self
            .entries
            .iter()
            .find(|e| e.owner.as_deref() == Some(sender) && e.address.path == path)
            .map(|e| e.key);
        if let Some(key) = key {
            self.read(key, self.timing.reread);
        }
    }

    fn command(&mut self, command: Command) {
        let (key, x, y) = match command {
            Command::OpenMenu { key, id, changed } => return self.open_menu(key, id, changed),
            Command::WatchMenu { key, on } => return self.watch_menu(key, on),
            Command::MenuEvent {
                key,
                id,
                event,
                token,
            } => return self.menu_event(key, id, event, token),
            Command::Activate { key, x, y, .. }
            | Command::Secondary { key, x, y, .. }
            | Command::ContextMenu { key, x, y } => (key, x, y),
            Command::Scroll { key, .. } => (key, 0, 0),
        };
        let Some(entry) = self.entries.iter().find(|e| e.key == key) else {
            return;
        };
        let (Some(owner), true) = (entry.owner.clone(), self.jobs.len() < MAX_JOBS) else {
            return;
        };
        let path = entry.address.path.clone();
        let connection = self.connection.clone();
        self.job(async move {
            let to = Some(owner.as_str());
            let at = path.as_str();
            let interface = Some(ITEM_INTERFACE);
            match command {
                Command::OpenMenu { .. }
                | Command::WatchMenu { .. }
                | Command::MenuEvent { .. } => {}
                Command::Activate { ref token, .. } | Command::Secondary { ref token, .. } => {
                    if let Some(token) = token {
                        // No reply is waited for, so that this action does not fall behind the
                        // next; not every item knows the method anyway.
                        if let Ok(message) = provide_token(&owner, &path, token) {
                            drop(connection.send(&message).await);
                        }
                    }
                    let activate = matches!(command, Command::Activate { .. });
                    let method = if activate {
                        "Activate"
                    } else {
                        "SecondaryActivate"
                    };
                    let called = connection
                        .call_method(to, at, interface, method, &(x, y))
                        .await;
                    if activate && called.is_err_and(|e| unsupported(&e)) {
                        return Done::Notice(Notice::WantsMenu { key, x, y });
                    }
                }
                Command::ContextMenu { .. } => {
                    drop(
                        connection
                            .call_method(to, at, interface, "ContextMenu", &(x, y))
                            .await,
                    );
                }
                Command::Scroll { delta, .. } => {
                    drop(
                        connection
                            .call_method(to, at, interface, "Scroll", &(delta, "vertical"))
                            .await,
                    );
                }
            }
            Done::Nothing
        });
    }

    /// Hands the items that are shown to the bar, if they differ.
    fn publish(&self) {
        let mut items: Vec<Item> = self
            .entries
            .iter()
            .filter_map(|e| {
                let props = e.props.as_ref().filter(|p| p.status != Status::Passive)?;
                Some(Item {
                    key: e.key,
                    props: props.clone(),
                })
            })
            .collect();
        sort(&mut items);
        let mut state = self.state.borrow_mut();
        if state.items != items {
            state.items = items;
            state.changed = true;
        }
    }
}
