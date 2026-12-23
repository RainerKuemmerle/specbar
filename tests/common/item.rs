//! A tray item that can do what real ones do, and misbehave. Used by `tests/tray.rs` and
//! `examples/tray_item.rs`.
#![allow(dead_code)] // each user takes its own part

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use zbus::wire::{ObjectPath, OwnedObjectPath, OwnedVariant, Structure, Variant};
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
    /// The menu served at [`MENU_PATH`]: "plain", "huge", "deep", "cycle" or "hang".
    pub menu_kind: String,
    /// Counts what changes the menu.
    pub menu_revision: u32,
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
            menu_kind: String::new(),
            menu_revision: 0,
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

pub const MENU_PATH: &str = "/Menu";
pub const MENU_INTERFACE: &str = "com.canonical.dbusmenu";

type Properties = HashMap<String, OwnedVariant>;
/// An entry as `GetLayout` sends it.
pub type Node = (i32, Properties, Vec<OwnedVariant>);

fn node(id: i32, properties: &[(&str, Variant<'_>)], children: Vec<Node>) -> Node {
    let own = |value: Variant<'_>| OwnedVariant::try_from(value).unwrap();
    let properties = properties
        .iter()
        .map(|(k, v)| ((*k).to_owned(), own(v.try_clone().unwrap())))
        .collect();
    let children = children
        .into_iter()
        .map(|c| own(Variant::from(Structure::from(c))))
        .collect();
    (id, properties, children)
}

fn entry(id: i32, label: &str) -> Node {
    node(id, &[("label", label.into())], Vec::new())
}

fn separator(id: i32) -> Node {
    node(id, &[("type", "separator".into())], Vec::new())
}

fn submenu(id: i32, label: &str, children: Vec<Node>) -> Node {
    let properties = [
        ("label", label.into()),
        ("children-display", "submenu".into()),
    ];
    node(id, &properties, children)
}

/// The whole menu of one kind.
fn layout(kind: &str, revision: u32) -> Node {
    let children = match kind {
        "huge" => (1..3000)
            .map(|i| {
                entry(
                    i,
                    &format!("Entry {i} {}", "long ".repeat((i % 7) as usize)),
                )
            })
            .collect(),
        // Deeper than is shown; the bus itself gives up not much further down.
        "deep" => {
            let mut inner = entry(12, "The bottom");
            for id in (1..12).rev() {
                inner = submenu(id, &format!("Level {id}"), vec![inner]);
            }
            vec![inner]
        }
        // A submenu that holds itself, as far as anyone can tell from its numbers.
        "cycle" => vec![submenu(1, "Again", vec![submenu(1, "Again", Vec::new())])],
        // What the screenshots show.
        "demo" => vec![
            node(
                1,
                &[
                    ("label", "Open folder".into()),
                    ("icon-name", "folder".into()),
                ],
                Vec::new(),
            ),
            node(
                2,
                &[
                    ("label", "Pause syncing".into()),
                    ("toggle-type", "checkmark".into()),
                    ("toggle-state", 0.into()),
                ],
                Vec::new(),
            ),
            node(
                3,
                &[
                    ("label", "Notify me".into()),
                    ("toggle-type", "checkmark".into()),
                    ("toggle-state", 1.into()),
                ],
                Vec::new(),
            ),
            submenu(
                4,
                "Recent files",
                vec![entry(5, "Shopping list.txt"), entry(6, "Holiday.jpg")],
            ),
            separator(7),
            node(
                8,
                &[("label", "Up to date".into()), ("enabled", false.into())],
                Vec::new(),
            ),
            entry(9, "Quit"),
        ],
        _ => vec![
            entry(1, "_Open"),
            entry(2, &format!("Changes: {revision}")),
            separator(3),
            node(
                4,
                &[
                    ("label", "Checked".into()),
                    ("toggle-type", "checkmark".into()),
                    ("toggle-state", 1.into()),
                ],
                Vec::new(),
            ),
            node(
                5,
                &[
                    ("label", "Radio, off".into()),
                    ("toggle-type", "radio".into()),
                    ("toggle-state", 0.into()),
                ],
                Vec::new(),
            ),
            node(
                6,
                &[("label", "Disabled".into()), ("enabled", false.into())],
                Vec::new(),
            ),
            node(
                7,
                &[("label", "Hidden".into()), ("visible", false.into())],
                Vec::new(),
            ),
            node(
                8,
                &[
                    ("label", "With an icon".into()),
                    ("icon-name", "folder".into()),
                ],
                Vec::new(),
            ),
            separator(9),
            submenu(
                10,
                "More",
                vec![
                    entry(11, "One"),
                    submenu(12, "Deeper", vec![entry(13, "The last")]),
                ],
            ),
        ],
    };
    node(0, &[("children-display", "submenu".into())], children)
}

fn find(node: Node, id: i32) -> Option<Node> {
    if node.0 == id {
        return Some(node);
    }
    node.2.into_iter().find_map(|child| {
        let child: Structure<'_> = Variant::from(child).try_into().ok()?;
        find(Node::try_from(child).ok()?, id)
    })
}

pub struct Menu {
    pub spec: Shared,
    pub log: Log,
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn about_to_show(&self, id: i32) -> bool {
        self.note(format!("AboutToShow {id}"));
        false
    }

    async fn get_layout(
        &self,
        parent: i32,
        _depth: i32,
        _names: Vec<String>,
    ) -> fdo::Result<(u32, Node)> {
        let (kind, revision) = {
            let spec = self.spec.lock().unwrap();
            (spec.menu_kind.clone(), spec.menu_revision)
        };
        if kind == "hang" {
            std::future::pending::<()>().await;
        }
        let node = find(layout(&kind, revision), parent)
            .ok_or_else(|| fdo::Error::InvalidArgs("no such entry".into()))?;
        Ok((revision, node))
    }

    fn event(&self, id: i32, name: &str, _data: Variant<'_>, _timestamp: u32) {
        self.note(format!("Event {id} {name}"));
    }
}

impl Menu {
    fn note(&self, call: String) {
        println!("{call}");
        self.log.lock().unwrap().push(call);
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
            .serve_at(
                MENU_PATH,
                Menu {
                    spec: Arc::clone(&spec),
                    log: Arc::clone(&log),
                },
            )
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

    pub async fn menu_changed(&self) -> zbus::Result<()> {
        self.change(|spec| spec.menu_revision += 1);
        let revision = self.spec.lock().unwrap().menu_revision;
        let body = (revision, 0i32);
        self.connection
            .emit_signal(
                None::<&str>,
                MENU_PATH,
                MENU_INTERFACE,
                "LayoutUpdated",
                &body,
            )
            .await
    }

    pub fn change(&self, change: impl FnOnce(&mut Spec)) {
        change(&mut self.spec.lock().unwrap());
    }

    pub fn calls(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}
