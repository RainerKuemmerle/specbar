//! UPower on the system bus: one future, polled by the bar's loop. Any signal about something that
//! is shown leads to reading everything again, in one job next to the message stream, so that
//! nothing can drift and a UPower that does not answer delays nothing else.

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
use zbus::message::Type;
use zbus::wire::{DeserializeDict, OwnedObjectPath, OwnedVariant, Type as WireType, as_variant};
use zbus::{Connection, Message, MessageStream, connection};
use zruntime::{Runtime, Shared};

use super::{Device, MAX_BATTERIES, Snapshot, State};

const UPOWER: &str = "org.freedesktop.UPower";
const PATH: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
/// Devices of any kind that are looked at.
const MAX_DEVICES: usize = 32;
/// Messages that may wait while one is handled.
const QUEUE: usize = 256;
/// The properties whose changes show; UPower changes others with every look at the hardware.
const RELEVANT: [&str; 11] = [
    "OnBattery",
    "Type",
    "PowerSupply",
    "IsPresent",
    "Percentage",
    "State",
    "TimeToEmpty",
    "TimeToFull",
    "Energy",
    "EnergyFull",
    "EnergyRate",
];

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// How long a call may take.
    pub call: Duration,
    /// The delay before the first retry, which doubles up to `longest`.
    pub first: Duration,
    pub longest: Duration,
    /// A connection that worked for this long was good: the next delay is the first again.
    pub settled: Duration,
    /// The least time between two reads, so that a flood of signals costs little.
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

fn publish(state: &RefCell<State>, snapshot: Option<Snapshot>) {
    let mut state = state.borrow_mut();
    if state.snapshot != snapshot {
        state.snapshot = snapshot;
        state.changed = true;
    }
}

/// Watches UPower, and connects again when the bus goes.
pub(super) async fn run(
    runtime: Runtime<Shared>,
    address: String,
    timing: Timing,
    state: Rc<RefCell<State>>,
) {
    let mut delay = timing.first;
    let mut said = false;
    // UPower is asked to start once, not after it has been stopped.
    let mut start = true;
    loop {
        let since = Instant::now();
        let Err(error) = serve(&runtime, &address, timing, &state, &mut start).await;
        publish(&state, None);
        if since.elapsed() >= timing.settled {
            delay = timing.first;
            said = false;
        }
        if !said {
            eprintln!("specbar: system bus: {error}; running without a battery");
            said = true;
        }
        runtime.sleep(delay).await;
        delay = (delay * 2).min(timing.longest);
    }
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

type Job = Pin<Box<dyn Future<Output = Option<Snapshot>>>>;

enum Event {
    Message(Box<Message>),
    Lost(String),
    Read(Option<Snapshot>),
}

/// One connection, until it is lost.
async fn serve(
    runtime: &Runtime<Shared>,
    address: &str,
    timing: Timing,
    state: &RefCell<State>,
    start: &mut bool,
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
            "type='signal',sender='{DBUS}',interface='{DBUS}',member='NameOwnerChanged',arg0='{UPOWER}'"
        ),
        format!("type='signal',sender='{UPOWER}',path_namespace='{PATH}'"),
    ];
    for rule in &rules {
        bus(&connection, "AddMatch", &rule.as_str()).await?;
    }
    // Calls go to the owner's own name, which cannot start anything.
    let mut owner = bus(&connection, "GetNameOwner", &UPOWER)
        .await
        .ok()
        .and_then(|reply| reply.body().deserialize::<String>().ok());
    if std::mem::take(start) && owner.is_none() {
        // Its appearance is announced; an error only means that there is none to start.
        if bus(&connection, "StartServiceByName", &(UPOWER, 0u32))
            .await
            .is_err()
        {
            eprintln!("specbar: UPower is not running; no battery until it is");
        }
    }

    let mut stale = true;
    // Before the next read: nothing at first, then a moment to gather signals, and longer after
    // a failure.
    let mut pause = Duration::ZERO;
    let mut retry = timing.first;
    let mut job: Option<Job> = None;
    loop {
        if stale
            && job.is_none()
            && let Some(owner) = owner.clone()
        {
            stale = false;
            let connection = connection.clone();
            let runtime = runtime.clone();
            job = Some(Box::pin(async move {
                if !pause.is_zero() {
                    runtime.sleep(pause).await;
                }
                read(&connection, &owner).await
            }));
            pause = timing.reread;
        }
        let event = poll_fn(|cx| {
            // The stream first: it must be drained for replies to arrive.
            if let Poll::Ready(message) = Pin::new(&mut stream).poll_next(cx) {
                return Poll::Ready(match message {
                    Some(Ok(message)) => Event::Message(Box::new(message)),
                    Some(Err(error)) => Event::Lost(error.to_string()),
                    None => Event::Lost("connection closed".to_owned()),
                });
            }
            if let Some(reading) = &mut job
                && let Poll::Ready(read) = reading.as_mut().poll(cx)
            {
                job = None;
                return Poll::Ready(Event::Read(read));
            }
            Poll::Pending
        })
        .await;

        match event {
            Event::Lost(why) => return Err(failure(&why)),
            Event::Read(Some(snapshot)) => {
                retry = timing.first;
                publish(state, Some(snapshot));
            }
            // It does not answer: hidden, and asked again later.
            Event::Read(None) => {
                publish(state, None);
                stale = true;
                pause = retry;
                retry = (retry * 2).min(timing.longest);
            }
            Event::Message(message) => match signal(&message, owner.as_deref()) {
                Signal::Other => {}
                Signal::Changed => stale = true,
                Signal::Owner(new) => {
                    // What is being read is the old one's.
                    job = None;
                    owner = new;
                    stale = true;
                    pause = Duration::ZERO;
                    retry = timing.first;
                    if owner.is_none() {
                        publish(state, None);
                    }
                }
            },
        }
    }
}

enum Signal {
    Other,
    /// Something shown may have.
    Changed,
    Owner(Option<String>),
}

fn signal(message: &Message, owner: Option<&str>) -> Signal {
    if message.message_type() != Type::Signal {
        return Signal::Other;
    }
    let header = message.header();
    let (Some(sender), Some(interface), Some(member)) = (
        header.sender().map(|s| s.as_str()),
        header.interface().map(|i| i.as_str()),
        header.member().map(|m| m.as_str()),
    ) else {
        return Signal::Other;
    };
    if (sender, interface, member) == (DBUS, DBUS, "NameOwnerChanged") {
        let body = message.body();
        return match body.deserialize::<(&str, &str, &str)>() {
            Ok((UPOWER, _, new)) => Signal::Owner((!new.is_empty()).then(|| new.to_owned())),
            _ => Signal::Other,
        };
    }
    if Some(sender) != owner {
        return Signal::Other;
    }
    match (interface, member) {
        (UPOWER, "DeviceAdded" | "DeviceRemoved") => Signal::Changed,
        (PROPERTIES, "PropertiesChanged") => {
            let body = message.body();
            let relevant = |name: &str| RELEVANT.contains(&name);
            match body.deserialize::<(&str, HashMap<String, OwnedVariant>, Vec<String>)>() {
                Ok((_, changed, gone))
                    if changed.keys().any(|k| relevant(k)) || gone.iter().any(|k| relevant(k)) =>
                {
                    Signal::Changed
                }
                _ => Signal::Other,
            }
        }
        _ => Signal::Other,
    }
}

#[derive(Debug, Default, DeserializeDict, WireType)]
#[zvariant(signature = "a{sv}", rename_all = "PascalCase")]
struct Raw {
    #[zvariant(rename = "Type")]
    kind: Option<u32>,
    power_supply: Option<bool>,
    is_present: Option<bool>,
    percentage: Option<f64>,
    state: Option<u32>,
    time_to_empty: Option<i64>,
    time_to_full: Option<i64>,
    energy: Option<f64>,
    energy_full: Option<f64>,
    energy_rate: Option<f64>,
}

impl Raw {
    /// The battery that this is, if it is one that powers the machine.
    fn battery(self) -> Option<Device> {
        const BATTERY: u32 = 2;
        let ours = self.kind == Some(BATTERY)
            && self.power_supply == Some(true)
            && self.is_present == Some(true);
        if !ours {
            return None;
        }
        Device {
            percentage: self.percentage?,
            state: self.state.unwrap_or_default(),
            time_to_empty: self.time_to_empty.unwrap_or_default(),
            time_to_full: self.time_to_full.unwrap_or_default(),
            energy: self.energy.unwrap_or_default(),
            energy_full: self.energy_full.unwrap_or_default(),
            energy_rate: self.energy_rate.unwrap_or_default(),
        }
        .checked()
    }
}

/// Everything, or `None` if UPower does not say. A device that cannot be read is left out.
async fn read(connection: &Connection, to: &str) -> Option<Snapshot> {
    let to = Some(to);
    let reply = connection
        .call_method(to, PATH, Some(PROPERTIES), "Get", &(UPOWER, "OnBattery"))
        .await
        .ok()?;
    let body = reply.body();
    let on_battery: as_variant::Deserialize<'_, bool> = body.deserialize().ok()?;
    let reply = connection
        .call_method(to, PATH, Some(UPOWER), "EnumerateDevices", &())
        .await
        .ok()?;
    let mut devices: Vec<OwnedObjectPath> = reply.body().deserialize().ok()?;
    // A stable order, whatever UPower's is.
    devices.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    let mut batteries = Vec::new();
    for path in devices.iter().take(MAX_DEVICES) {
        let reply = connection
            .call_method(to, path.as_str(), Some(PROPERTIES), "GetAll", &DEVICE)
            .await;
        let reply = match reply {
            Ok(reply) => reply,
            // No answer in time: not another dozen calls.
            Err(zbus::Error::InputOutput(_)) => return None,
            Err(_) => continue,
        };
        let raw = reply.body().deserialize::<Raw>();
        batteries.extend(raw.ok().and_then(Raw::battery));
        if batteries.len() == MAX_BATTERIES {
            break;
        }
    }
    Some(Snapshot {
        on_battery: on_battery.0,
        batteries,
    })
}
