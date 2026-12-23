//! A tray item that can do what real ones do, and misbehave. Used by `tests/tray.rs` and
//! `examples/tray_item.rs`.
#![allow(dead_code)] // each user takes its own part

use std::sync::{Arc, Mutex};

use zbus::wire::{ObjectPath, OwnedObjectPath};
use zbus::{Connection, connection, fdo, interface};

pub const INTERFACE: &str = "org.kde.StatusNotifierItem";
pub const WATCHER: &str = "org.kde.StatusNotifierWatcher";
pub const WATCHER_PATH: &str = "/StatusNotifierWatcher";
pub const PATH: &str = "/StatusNotifierItem";

pub type Pixmap = (i32, i32, Vec<u8>);

#[derive(Clone)]
pub struct Spec {
    pub id: String,
    pub title: String,
    pub status: String,
    pub icon_name: String,
    pub pixmaps: Vec<Pixmap>,
    pub attention_name: String,
    pub overlay_name: String,
    pub theme_path: String,
    pub tooltip: (String, String),
    pub menu: String,
    pub item_is_menu: bool,
    /// Has `Activate` and takes a token.
    pub activate: bool,
    /// Never answers for its title, and so for `GetAll`.
    pub hang: bool,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            id: "test".into(),
            title: "Test".into(),
            status: "Active".into(),
            icon_name: String::new(),
            pixmaps: Vec::new(),
            attention_name: String::new(),
            overlay_name: String::new(),
            theme_path: String::new(),
            tooltip: Default::default(),
            menu: "/NO_DBUSMENU".into(),
            item_is_menu: false,
            activate: true,
            hang: false,
        }
    }
}

/// A square of one colour, as the bus wants it.
pub fn square(side: i32, argb: [u8; 4]) -> Pixmap {
    (side, side, argb.repeat((side * side) as usize))
}

/// The calls that arrived, in order.
pub type Log = Arc<Mutex<Vec<String>>>;
pub type Shared = Arc<Mutex<Spec>>;

pub struct Item {
    pub spec: Shared,
    pub log: Log,
}

impl Item {
    fn spec(&self) -> Spec {
        self.spec.lock().unwrap().clone()
    }

    fn note(&self, call: String) {
        println!("{call}");
        self.log.lock().unwrap().push(call);
    }
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn id(&self) -> String {
        self.spec().id
    }

    #[zbus(property)]
    async fn title(&self) -> String {
        if self.spec().hang {
            std::future::pending::<()>().await;
        }
        self.spec().title
    }

    #[zbus(property)]
    fn status(&self) -> String {
        self.spec().status
    }

    #[zbus(property)]
    fn icon_name(&self) -> String {
        self.spec().icon_name
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Pixmap> {
        self.spec().pixmaps
    }

    #[zbus(property)]
    fn attention_icon_name(&self) -> String {
        self.spec().attention_name
    }

    #[zbus(property)]
    fn overlay_icon_name(&self) -> String {
        self.spec().overlay_name
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> String {
        self.spec().theme_path
    }

    #[zbus(property)]
    fn tool_tip(&self) -> (String, Vec<Pixmap>, String, String) {
        let (title, description) = self.spec().tooltip;
        (String::new(), Vec::new(), title, description)
    }

    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        ObjectPath::try_from(self.spec().menu).unwrap().into()
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        self.spec().item_is_menu
    }

    fn activate(&self, x: i32, y: i32) -> fdo::Result<()> {
        if !self.spec().activate {
            return Err(fdo::Error::UnknownMethod("no Activate".into()));
        }
        self.note(format!("Activate {x} {y}"));
        Ok(())
    }

    fn secondary_activate(&self, x: i32, y: i32) {
        self.note(format!("SecondaryActivate {x} {y}"));
    }

    fn context_menu(&self, x: i32, y: i32) {
        self.note(format!("ContextMenu {x} {y}"));
    }

    fn scroll(&self, delta: i32, orientation: &str) {
        self.note(format!("Scroll {delta} {orientation}"));
    }

    fn provide_xdg_activation_token(&self, token: &str) {
        self.note(format!("Token {token}"));
    }
}

/// One application: a connection with an item on it.
pub struct App {
    pub connection: Connection,
    pub spec: Shared,
    pub log: Log,
    pub path: String,
}

impl App {
    pub async fn new(address: &str, path: &str, spec: Spec) -> zbus::Result<Self> {
        let spec = Arc::new(Mutex::new(spec));
        let log = Log::default();
        let item = Item {
            spec: Arc::clone(&spec),
            log: Arc::clone(&log),
        };
        let connection = connection::Builder::address(address)
            .serve_at(path, item)
            .build()
            .await?;
        Ok(Self {
            connection,
            spec,
            log,
            path: path.to_owned(),
        })
    }

    pub fn unique(&self) -> String {
        self.connection.unique_name().unwrap().to_string()
    }

    /// Tells the watcher of `service`: a bus name or an object path.
    pub async fn register(&self, service: &str) -> zbus::Result<()> {
        self.connection
            .call_method(
                Some(WATCHER),
                WATCHER_PATH,
                Some(WATCHER),
                "RegisterStatusNotifierItem",
                &service,
            )
            .await
            .map(drop)
    }

    pub async fn signal(&self, name: &str) -> zbus::Result<()> {
        self.connection
            .emit_signal(None::<&str>, self.path.as_str(), INTERFACE, name, &())
            .await
    }

    pub fn change(&self, change: impl FnOnce(&mut Spec)) {
        change(&mut self.spec.lock().unwrap());
    }

    pub fn calls(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}
