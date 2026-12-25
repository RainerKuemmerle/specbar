//! The tray of the bars: one for all of them, the picture of each item, and what a click does.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::task::{Context, Poll};

use wayland_client::QueueHandle;
use zruntime::{Runtime, Shared};

use super::{App, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, output_size};
use crate::config::Edge;
use crate::config::{Config, Item};
use crate::icons::Icons;
use crate::layout::TrayIcon;
use crate::scene::Picture;
use crate::tray::menu::Entry;
use crate::tray::{self, Command, Notice, Timing, Tray, themed};
use crate::wayland::activation::Click;

pub(super) struct TrayState {
    /// Nothing more to start: it runs, or is not wanted.
    started: bool,
    icons: Vec<TrayIcon>,
    /// Where the items' icons were found.
    pub(super) found: themed::Found,
    /// Menus that arrived, and items whose open menu changed, for the menu to take.
    pub(super) menus: Vec<(u64, i32, Option<Rc<Entry>>)>,
    pub(super) changed_menus: Vec<u64>,
    pub(super) tray: Tray,
}

impl TrayState {
    pub(super) fn new(config: &Config) -> Self {
        Self {
            tray: Tray::off(),
            started: !config.shows(Item::Tray),
            icons: Vec::new(),
            found: themed::Found::default(),
            menus: Vec::new(),
            changed_menus: Vec::new(),
        }
    }

    /// Joins the bus. Only once there is a bar to show the icons on: a bar that cannot run must
    /// not take the watcher's name.
    pub(super) fn start(&mut self, runtime: &Runtime<Shared>) {
        if !std::mem::replace(&mut self.started, true) {
            self.tray = Tray::new(runtime, tray::session_address(), Timing::default());
        }
    }

    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        self.tray.poll(cx)
    }

    /// The icons to lay out, or `None` for no tray.
    pub(super) fn shown(&self) -> Option<&[TrayIcon]> {
        self.tray.present().then_some(&self.icons)
    }

    pub(super) fn tooltip(&self, key: u64) -> Option<String> {
        Some(self.tray.item(key)?.tooltip())
    }
}

/// Another number whenever a file is written again.
fn revision(path: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    if let Ok(data) = std::fs::metadata(path) {
        (data.len(), data.modified().ok()).hash(&mut hasher);
    }
    hasher.finish()
}

/// Where an icon's pixels come from: a file that the item names or keeps in its own directory,
/// the theme, the item's pixels, or else the theme's fallback.
fn picture(
    icon: &tray::Icon,
    theme_path: &str,
    px: u32,
    icons: &mut Icons,
    found: &mut themed::Found,
) -> Picture {
    let named = |name: &str, revision| Picture::Named {
        name: Rc::from(name),
        revision,
    };
    let name = icon.name.as_str();
    if name.starts_with('/') && std::path::Path::new(name).is_file() {
        return named(name, revision(name));
    }
    let own = found.find(theme_path, name, px);
    if let Some(path) = own.as_deref().and_then(|p| p.to_str()) {
        return named(path, revision(path));
    }
    if !name.is_empty() && found.in_theme(name, |name| icons.has(name)) {
        return named(name, 0);
    }
    match icon.image(px) {
        Some(image) => Picture::Pixels(image),
        None => named(name, 0),
    }
}

impl App {
    /// Takes over what the tray has to tell, and sends what waited for a token.
    pub(super) fn update_tray(&mut self) {
        if self.ready && !self.outputs.is_empty() {
            self.tray.start(&self.runtime);
        }
        for action in self.activation.take_ready() {
            let clicked = matches!(action, Command::MenuEvent { .. });
            self.tray.tray.send(action);
            if clicked {
                // The menu's end, held back so that it follows the click.
                for command in std::mem::take(&mut self.menus.after_click) {
                    self.tray.tray.send(command);
                }
            }
        }
        for notice in self.tray.tray.take_notices() {
            match notice {
                Notice::WantsMenu { key, x, y } => {
                    let item = self.tray.tray.item(key);
                    if item.is_some_and(|i| !i.props.menu.is_empty()) {
                        self.want_menu(key);
                    } else {
                        self.tray.tray.send(Command::ContextMenu { key, x, y });
                    }
                }
                Notice::Menu { key, id, entry } => self.tray.menus.push((key, id, entry)),
                Notice::MenuChanged { key } => self.tray.changed_menus.push(key),
            }
        }
        if !self.tray.tray.take_changed() {
            return;
        }
        self.picture_tray();
        self.dirty = true;
    }

    /// The picture of each item, as the configuration and the icon theme have it.
    pub(super) fn picture_tray(&mut self) {
        // Room for any output scale.
        let sizes = std::iter::once(&self.config).chain(&self.sections);
        let largest = sizes.map(|c| c.tray.icon_size).max().unwrap_or_default();
        let px = largest * 2;
        let items = self.tray.tray.items();
        let icons = &mut self.icons;
        let found = &mut self.tray.found;
        found.round();
        self.tray.icons = items
            .iter()
            .map(|item| {
                let path = &item.props.theme_path;
                let overlay = &item.props.overlay;
                TrayIcon {
                    key: item.key,
                    picture: picture(item.icon(), path, px, icons, found),
                    overlay: (!overlay.is_empty())
                        .then(|| picture(overlay, path, px / 2, icons, found)),
                }
            })
            .collect();
    }

    /// Left activates, middle is the secondary action, right asks for the menu.
    pub(super) fn tray_click(
        &mut self,
        key: u64,
        button: u32,
        (serial, seat): (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        let Some(item) = self.tray.tray.item(key) else {
            return;
        };
        let (x, y) = self.pointer_on_output();
        let has_menu = !item.props.menu.is_empty();
        let item_is_menu = item.props.item_is_menu;
        self.menus.clicked(key, (serial, seat), self.pointer_bar);
        let action = match button {
            BTN_LEFT if !item_is_menu => Command::Activate {
                key,
                x,
                y,
                token: None,
            },
            BTN_LEFT | BTN_RIGHT if has_menu => return self.want_menu(key),
            BTN_LEFT | BTN_RIGHT => {
                return self.tray.tray.send(Command::ContextMenu { key, x, y });
            }
            BTN_MIDDLE => Command::Secondary {
                key,
                x,
                y,
                token: None,
            },
            _ => return,
        };
        let seat = self.seats.iter().find(|s| s.name == seat);
        let surface = self
            .outputs
            .iter()
            .filter_map(|o| o.bar.as_ref())
            .find(|b| Some(b.id) == self.pointer_bar)
            .map(|b| b.surface());
        let click = seat.zip(surface).map(|(seat, surface)| Click {
            serial,
            seat: &seat.proxy,
            surface,
        });
        self.activation.tray(action, click, queue);
    }

    /// Where the pointer is on the output, as nearly as is known: its place on the bar, and where
    /// the bar's edge is.
    fn pointer_on_output(&self) -> (i32, i32) {
        let (mut x, mut y) = (self.pointer_at.0 as i32, self.pointer_at.1 as i32);
        let under = self.outputs.iter().find_map(|o| {
            let bar = o.bar.as_ref().filter(|b| Some(b.id) == self.pointer_bar)?;
            Some((bar.edge, bar.size?, output_size(o)?))
        });
        match under {
            Some((Edge::Right, size, output)) => x += (output.0 - size.0).max(0),
            Some((Edge::Bottom, size, output)) => y += (output.1 - size.1).max(0),
            _ => {}
        }
        (x, y)
    }

    /// One call for each notch, negative for up.
    pub(super) fn tray_scroll(&mut self, key: u64, notches: i32) {
        for _ in 0..notches.unsigned_abs() {
            let delta = notches.signum();
            self.tray.tray.send(Command::Scroll { key, delta });
        }
    }
}
