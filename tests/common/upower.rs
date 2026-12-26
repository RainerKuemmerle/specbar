//! A made-up UPower for a bus of one's own, which can be told what to say, also nonsense. It is
//! driven by lines of text:
//!
//! ```text
//! set NAME KEY=VALUE ...   add or change a device; KEY is type, supply, present, percentage,
//!                          state, empty, full, energy, energy_full or rate; VALUE may be "wrong"
//!                          (a property of another type). NAME starting "mouse" is a wireless
//!                          device, any other a laptop battery
//! remove NAME
//! ac on | ac off           mains power
//! vanish | appear          leave the bus and come back
//! hang on | hang off       stop answering
//! noise                    signals that say nothing
//! ```
#![allow(dead_code)] // each user takes its own part

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::future::poll_fn;
use std::pin::Pin;
use std::task::Poll;

use zbus::export::futures_core::Stream;
use zbus::message::Type;
use zbus::wire::{ObjectPath, Variant};
use zbus::{Connection, Message, MessageStream, connection};

const NAME: &str = "org.freedesktop.UPower";
const PATH: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

#[derive(Default)]
struct World {
    /// Name and its properties as words.
    devices: BTreeMap<String, BTreeMap<String, String>>,
    on_battery: bool,
    hang: bool,
}

pub struct UPower {
    connection: Connection,
    world: RefCell<World>,
    /// How often the devices have been asked for.
    pub reads: std::cell::Cell<usize>,
}

fn path(name: &str) -> String {
    format!("{PATH}/devices/{name}")
}

/// The property that a key of `set` stands for, with `word` as its value.
fn property(key: &str, word: &str) -> Option<(&'static str, Variant<'static>)> {
    let name = match key {
        "type" => "Type",
        "supply" => "PowerSupply",
        "present" => "IsPresent",
        "percentage" => "Percentage",
        "state" => "State",
        "empty" => "TimeToEmpty",
        "full" => "TimeToFull",
        "energy" => "Energy",
        "energy_full" => "EnergyFull",
        "rate" => "EnergyRate",
        _ => return None,
    };
    let value = match key {
        _ if word == "wrong" => Variant::from("wrong".to_owned()),
        "type" | "state" => Variant::from(word.parse::<u32>().unwrap_or(0)),
        "supply" | "present" => Variant::from(word == "1"),
        "empty" | "full" => Variant::from(word.parse::<i64>().unwrap_or(0)),
        _ => Variant::from(word.parse::<f64>().unwrap_or(f64::NAN)),
    };
    Some((name, value))
}

impl UPower {
    pub async fn new(address: &str) -> zbus::Result<Self> {
        let connection = connection::Builder::address(address).build().await?;
        Ok(Self {
            connection,
            world: RefCell::default(),
            reads: std::cell::Cell::default(),
        })
    }

    pub async fn appear(&self) -> zbus::Result<()> {
        self.connection.request_name(NAME).await?;
        Ok(())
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

    async fn answer(&self, message: &Message) -> zbus::Result<()> {
        let header = message.header();
        let path_of = header.path().map(|p| p.as_str()).unwrap_or_default();
        let member = header.member().map(|m| m.as_str()).unwrap_or_default();
        match member {
            "Get" => {
                let on_battery = self.world.borrow().on_battery;
                self.connection
                    .reply(&header, &Variant::from(on_battery))
                    .await
            }
            "EnumerateDevices" => {
                self.reads.set(self.reads.get() + 1);
                let paths: Vec<String> = self
                    .world
                    .borrow()
                    .devices
                    .keys()
                    .map(|n| path(n))
                    .collect();
                let paths: Vec<ObjectPath<'_>> = paths
                    .iter()
                    .filter_map(|p| ObjectPath::try_from(p.as_str()).ok())
                    .collect();
                self.connection.reply(&header, &paths).await
            }
            "GetAll" => {
                let properties: Option<HashMap<&str, Variant<'_>>> = {
                    let world = self.world.borrow();
                    world
                        .devices
                        .iter()
                        .find(|(name, _)| path(name) == path_of)
                        .map(|(_, set)| set.iter().filter_map(|(k, v)| property(k, v)).collect())
                };
                match properties {
                    Some(properties) => self.connection.reply(&header, &properties).await,
                    None => {
                        let name = "org.freedesktop.DBus.Error.UnknownObject";
                        self.connection.reply_error(&header, name, &"gone").await
                    }
                }
            }
            _ => {
                let name = "org.freedesktop.DBus.Error.UnknownMethod";
                self.connection.reply_error(&header, name, &"no").await
            }
        }
    }

    async fn changed(
        &self,
        at: &str,
        interface: &str,
        changed: HashMap<&str, Variant<'_>>,
    ) -> zbus::Result<()> {
        let invalidated: Vec<&str> = Vec::new();
        let body = (interface, changed, invalidated);
        self.connection
            .emit_signal(None::<&str>, at, PROPERTIES, "PropertiesChanged", &body)
            .await
    }

    async fn device_signal(&self, member: &str, name: &str) -> zbus::Result<()> {
        let at = path(name);
        let object = ObjectPath::try_from(at.as_str())?;
        self.connection
            .emit_signal(None::<&str>, PATH, NAME, member, &object)
            .await
    }

    /// Does what one line says.
    pub async fn command(&self, line: &str) -> zbus::Result<()> {
        let mut words = line.split_whitespace();
        match (words.next().unwrap_or_default(), words.next()) {
            ("set", Some(name)) => {
                let new = !self.world.borrow().devices.contains_key(name);
                let changes: Vec<(&str, &str)> = words.filter_map(|w| w.split_once('=')).collect();
                {
                    let mut world = self.world.borrow_mut();
                    let device = world.devices.entry(name.to_owned()).or_insert_with(|| {
                        let mouse = name.starts_with("mouse");
                        [
                            ("type", if mouse { "5" } else { "2" }),
                            ("supply", if mouse { "0" } else { "1" }),
                            ("present", "1"),
                            ("percentage", "50"),
                            ("state", "2"),
                        ]
                        .map(|(k, v)| (k.to_owned(), v.to_owned()))
                        .into()
                    });
                    for (key, value) in &changes {
                        device.insert((*key).to_owned(), (*value).to_owned());
                    }
                }
                if new {
                    self.device_signal("DeviceAdded", name).await?;
                } else {
                    let changed = changes.iter().filter_map(|(k, v)| property(k, v)).collect();
                    self.changed(&path(name), DEVICE, changed).await?;
                }
            }
            ("remove", Some(name)) => {
                self.world.borrow_mut().devices.remove(name);
                self.device_signal("DeviceRemoved", name).await?;
            }
            ("ac", Some(state)) => {
                let on_battery = state == "off";
                self.world.borrow_mut().on_battery = on_battery;
                let changed = [("OnBattery", Variant::from(on_battery))].into();
                self.changed(PATH, NAME, changed).await?;
            }
            ("vanish", _) => {
                self.connection.release_name(NAME).await?;
            }
            ("appear", _) => self.appear().await?,
            ("hang", Some(state)) => self.world.borrow_mut().hang = state == "on",
            ("noise", _) => {
                self.connection
                    .emit_signal(None::<&str>, PATH, PROPERTIES, "PropertiesChanged", &42u32)
                    .await?;
                let changed = [("UpdateTime", Variant::from(1u64))].into();
                self.changed(PATH, NAME, changed).await?;
                self.device_signal("Nonsense", "x").await?;
            }
            _ => {}
        }
        Ok(())
    }
}
