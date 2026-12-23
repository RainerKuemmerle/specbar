//! `org.kde.StatusNotifierWatcher`, served whether or not the name is ours: only its owner gets
//! calls. The interface just notes what was registered; the host acts on it.

use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use zbus::message::Header;
use zbus::names::BusName;
use zbus::wire::ObjectPath;
use zbus::{fdo, interface};

pub(super) const NAME: &str = "org.kde.StatusNotifierWatcher";
pub(super) const PATH: &str = "/StatusNotifierWatcher";
/// Where an item is that registers with its bus name only.
const ITEM_PATH: &str = "/StatusNotifierItem";
const MAX_WAITING: usize = 128;
const MAX_LENGTH: usize = 255;

/// The bus name and object path of an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Address {
    pub bus: String,
    pub path: String,
}

impl Address {
    /// As registries list it.
    pub fn service(&self) -> String {
        format!("{}{}", self.bus, self.path)
    }

    /// Reads a registry entry, or what was passed to the watcher by `sender`: a bus name, an
    /// object path of the sender, or both joined.
    pub fn parse(service: &str, sender: Option<&str>) -> Option<Self> {
        if service.len() > 2 * MAX_LENGTH {
            return None;
        }
        let (bus, path) = match service.find('/') {
            Some(0) => (sender?, service),
            Some(at) => service.split_at(at),
            None => (service, ITEM_PATH),
        };
        let valid = bus.len() <= MAX_LENGTH
            && path.len() <= MAX_LENGTH
            && BusName::try_from(bus).is_ok()
            && ObjectPath::try_from(path).is_ok();
        valid.then(|| Self {
            bus: bus.to_owned(),
            path: path.to_owned(),
        })
    }
}

#[derive(Default)]
pub(super) struct Registry {
    /// What the property answers.
    pub items: Vec<String>,
    /// Registered and not yet seen by the host, with who did it.
    waiting: Vec<(Address, String)>,
    /// A host has registered.
    host_waiting: bool,
    waker: Option<Waker>,
}

impl Registry {
    fn wake(&mut self) {
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }

    /// Ready with what has been registered since the last time.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<(Vec<(Address, String)>, bool)> {
        if self.waiting.is_empty() && !self.host_waiting {
            self.waker = Some(cx.waker().clone());
            return Poll::Pending;
        }
        Poll::Ready((
            std::mem::take(&mut self.waiting),
            std::mem::take(&mut self.host_waiting),
        ))
    }
}

pub(super) struct Watcher(pub Arc<Mutex<Registry>>);

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(
        &self,
        service: &str,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        let sender = header.sender().map(|s| s.as_str());
        let invalid = || fdo::Error::InvalidArgs("not a status notifier item".into());
        let address = Address::parse(service, sender).ok_or_else(invalid)?;
        let mut registry = self.0.lock().map_err(|_| invalid())?;
        if registry.waiting.len() >= MAX_WAITING {
            return Err(fdo::Error::LimitsExceeded("too many items".into()));
        }
        let sender = sender.unwrap_or(&address.bus).to_owned();
        registry.waiting.push((address, sender));
        registry.wake();
        Ok(())
    }

    fn register_status_notifier_host(&self, _service: &str) {
        if let Ok(mut registry) = self.0.lock() {
            registry.host_waiting = true;
            registry.wake();
        }
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.0.lock().map(|r| r.items.clone()).unwrap_or_default()
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn protocol_version(&self) -> i32 {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registrations_of_all_forms() {
        let parsed = |s| Address::parse(s, Some(":1.7")).map(|a| a.service());
        assert_eq!(
            parsed("org.kde.StatusNotifierItem-1-1").as_deref(),
            Some("org.kde.StatusNotifierItem-1-1/StatusNotifierItem")
        );
        assert_eq!(parsed(":1.9").as_deref(), Some(":1.9/StatusNotifierItem"));
        assert_eq!(
            parsed("/org/ayatana/NotificationItem/x").as_deref(),
            Some(":1.7/org/ayatana/NotificationItem/x")
        );
        assert_eq!(parsed(":1.9/a/b").as_deref(), Some(":1.9/a/b"));
        let long = "a".repeat(600);
        for bad in ["", "no dots", "/bad//path", ":1.9/a/", &long] {
            assert_eq!(parsed(bad), None, "{bad:?}");
        }
        assert_eq!(Address::parse("/x", None), None);
    }
}
