//! The menu of a tray item: what is open, the pointer on it, and how it ends.
//!
//! The menu is asked for on the click and opened once it is there, so that a silent application
//! never holds a grab. Each level is a popup; only the first grabs, which keeps the pointer on the
//! bar's own surfaces, gives the bar the keyboard and ends everything on a click elsewhere.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::Duration;

use wayland_client::QueueHandle;
use wayland_client::protocol::{wl_seat, wl_surface};

use super::{App, FALLBACK_HEIGHT, output_size};
use crate::config::Edge;
use crate::layout::Part;
use crate::menu::{self, Hit, Params, View};
use crate::pointer::Scroll;
use crate::scene::Rect;
use crate::tray::menu::Entry;
use crate::tray::{Command, MenuEvent};
use crate::wayland::activation::Click;
use crate::wayland::popup::{self, Kind, Parent, Place, Popup};

/// Entries that one notch of the wheel scrolls.
const SCROLL_STEP: i32 = 3;
/// Popup ids of menus are apart from those of tooltips.
const FIRST_ID: u32 = 1 << 31;

/// The click that a menu answers.
#[derive(Clone, Copy)]
struct Request {
    key: u64,
    bar: u32,
    serial: u32,
    seat: u32,
}

struct Level {
    popup: Popup,
    /// The entry whose children these are, 0 for the first level.
    node: Entry,
    view: View,
    first: usize,
    highlight: Option<usize>,
    /// The entries are not those that were measured.
    stale_width: bool,
}

struct Open {
    request: Request,
    levels: Vec<Level>,
    /// The item's place on the bar, which the first level hangs on.
    anchor: Rect,
    /// Of the bar that the menu is on.
    edge: Edge,
    /// The height a level may have, and the scale it is drawn at.
    height: i32,
    scale: u32,
    /// The submenu that was asked for: the level it hangs on and its entry.
    wanted_sub: Option<(usize, i32)>,
    /// A changed menu is being read, and it has changed again since.
    reading: bool,
    changed_again: bool,
}

#[derive(Default)]
pub(super) struct Menus {
    open: Option<Open>,
    /// Asked for and not yet there.
    wanted: Option<Request>,
    /// The last click on a tray item.
    last: Option<Request>,
    /// The level under the pointer, and where on it.
    pub(super) under: Option<usize>,
    at: (f64, f64),
    /// What the pointer rests on: level and entry, and since when.
    resting: Option<(usize, usize)>,
    delay: Option<Pin<Box<dyn Future<Output = ()>>>>,
    due: bool,
    pub(super) scroll: Scroll<usize>,
    /// Level and entries that the wheel asks to scroll.
    scroll_wanted: Option<(usize, i32)>,
    /// The closing events of a clicked menu, to be sent after the click.
    pub(super) after_click: Vec<Command>,
    popups: u32,
}

impl Menus {
    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let Some(delay) = &mut self.delay else {
            return Poll::Pending;
        };
        std::task::ready!(delay.as_mut().poll(cx));
        self.delay = None;
        self.due = true;
        Poll::Ready(())
    }

    /// A menu is open or on its way.
    pub(super) fn busy(&self) -> bool {
        self.open.is_some() || self.wanted.is_some()
    }

    /// Open or on its way on the bar `bar`.
    pub(super) fn on(&self, bar: u32) -> bool {
        self.open.as_ref().is_some_and(|o| o.request.bar == bar)
            || self.wanted.is_some_and(|w| w.bar == bar)
    }

    pub(super) fn has(&self, popup: u32) -> bool {
        self.open
            .as_ref()
            .is_some_and(|o| o.levels.iter().any(|l| l.popup.id == popup))
    }

    pub(super) fn popups(&mut self) -> impl Iterator<Item = &mut Popup> {
        self.open
            .iter_mut()
            .flat_map(|o| o.levels.iter_mut().map(|l| &mut l.popup))
    }

    pub(super) fn scale(&self) -> u32 {
        self.open
            .as_ref()
            .map_or(crate::paint::UNSCALED, |o| o.scale)
    }

    pub(super) fn clicked(&mut self, key: u64, (serial, seat): (u32, u32), bar: Option<u32>) {
        self.last = bar.map(|bar| Request {
            key,
            bar,
            serial,
            seat,
        });
    }

    fn stop_resting(&mut self) {
        self.resting = None;
        self.delay = None;
        self.due = false;
    }
}

impl App {
    /// Asks for the menu of the item that was last clicked.
    pub(super) fn want_menu(&mut self, key: u64) {
        let Some(request) = self.menus.last.filter(|r| r.key == key) else {
            return;
        };
        self.close_menu();
        self.menus.wanted = Some(request);
        self.tray.tray.send(Command::OpenMenu {
            key,
            id: 0,
            changed: false,
        });
    }

    /// Closes what is open and forgets what was asked for.
    pub(super) fn close_menu(&mut self) {
        let closed = self.end_menu();
        for command in closed {
            self.tray.tray.send(command);
        }
    }

    /// Escape: the deepest submenu closes, or else the menu.
    pub(super) fn menu_escape(&mut self) {
        let levels = self.menus.open.as_ref().map_or(0, |o| o.levels.len());
        if levels > 1 {
            // The entry under a resting pointer must not open it again.
            self.menus.stop_resting();
            self.close_levels(levels - 1);
        } else {
            self.close_menu();
        }
    }

    /// As [`Self::close_menu`], but hands back what the application is still to be told.
    fn end_menu(&mut self) -> Vec<Command> {
        self.menus.wanted = None;
        self.menus.under = None;
        self.menus.stop_resting();
        let Some(mut open) = self.menus.open.take() else {
            return Vec::new();
        };
        let key = open.request.key;
        let mut commands = Vec::new();
        // The deepest popup first, as the protocol asks.
        while let Some(level) = open.levels.pop() {
            commands.push(event(key, level.node.id, MenuEvent::Closed));
        }
        commands.push(Command::WatchMenu { key, on: false });
        self.text.trim();
        commands
    }

    /// Closes the levels after the first `keep`.
    fn close_levels(&mut self, keep: usize) {
        let Some(open) = &mut self.menus.open else {
            return;
        };
        open.wanted_sub = None;
        let key = open.request.key;
        while open.levels.len() > keep.max(1) {
            if let Some(level) = open.levels.pop() {
                self.tray
                    .tray
                    .send(event(key, level.node.id, MenuEvent::Closed));
            }
        }
        if self.menus.under.is_some_and(|under| under >= keep) {
            self.menus.under = None;
        }
    }

    /// Takes over a menu that has arrived, acts when the pointer has rested, and draws.
    pub(super) fn update_menu(&mut self, queue: &QueueHandle<Self>) {
        for (key, id, entry) in std::mem::take(&mut self.tray.menus) {
            let wanted = self.menus.wanted.filter(|w| w.key == key);
            if let Some(request) = wanted.filter(|_| id == 0) {
                self.menus.wanted = None;
                if let Some(entry) = entry {
                    self.open_menu(request, Rc::unwrap_or_clone(entry), queue);
                }
            } else if self
                .menus
                .open
                .as_ref()
                .is_some_and(|o| o.request.key == key)
            {
                if id == 0 {
                    self.menu_changed_to(entry.map(Rc::unwrap_or_clone), queue);
                } else if let Some(entry) = entry {
                    self.open_submenu(id, Rc::unwrap_or_clone(entry), queue);
                }
            }
        }
        for key in std::mem::take(&mut self.tray.changed_menus) {
            let Some(open) = self.menus.open.as_mut().filter(|o| o.request.key == key) else {
                continue;
            };
            if std::mem::replace(&mut open.reading, true) {
                open.changed_again = true;
            } else {
                self.tray.tray.send(Command::OpenMenu {
                    key,
                    id: 0,
                    changed: true,
                });
            }
        }
        // An item that has gone takes its menu along.
        let asked = self.menus.open.as_ref().map(|o| o.request);
        if let Some(request) = asked.or(self.menus.wanted)
            && self
                .tray
                .tray
                .item(request.key)
                .is_none_or(|i| i.props.menu.is_empty())
        {
            self.close_menu();
        }
        if std::mem::take(&mut self.menus.due)
            && let Some((level, index)) = self.menus.resting
        {
            self.rest_on(level, index);
        }
        if let Some((level, by)) = self.menus.scroll_wanted.take() {
            self.scroll_menu(level, by, queue);
        }
        self.draw_menu(queue);
    }

    fn open_menu(&mut self, request: Request, node: Entry, queue: &QueueHandle<Self>) {
        if node.children.is_empty() {
            return;
        }
        let Some((scale, edge, size, room, target)) = self.outputs.iter().find_map(|o| {
            let bar = o.bar.as_ref().filter(|b| b.id == request.bar)?;
            let target = bar
                .targets
                .iter()
                .find(|t| t.id.part == Part::Tray(request.key))?;
            let size = bar.size?;
            // Beside a horizontal bar, what it leaves of the output.
            let room = if bar.edge.horizontal() {
                let height = output_size(o).map_or(FALLBACK_HEIGHT, |(_, height)| height);
                (height - size.1).max(1)
            } else {
                size.1
            };
            Some((bar.scale(o.scale), bar.edge, size, room, target.rect))
        }) else {
            return;
        };
        let Some(anchor) = popup::beside(edge, size, target) else {
            return;
        };
        self.close_calendar();
        self.tooltips.dismissed = true;
        self.close_tooltip();
        for bar in self.outputs.iter_mut().filter_map(|o| o.bar.as_mut()) {
            bar.popup = None;
        }
        let open = Open {
            request,
            levels: Vec::new(),
            anchor,
            edge,
            height: room,
            scale,
            wanted_sub: None,
            reading: false,
            changed_again: false,
        };
        self.menus.open = Some(open);
        if !self.push_level(node, queue) {
            self.menus.open = None;
            return;
        }
        let key = request.key;
        self.tray.tray.send(event(key, 0, MenuEvent::Opened));
        self.tray.tray.send(Command::WatchMenu { key, on: true });
    }

    fn open_submenu(&mut self, id: i32, node: Entry, queue: &QueueHandle<Self>) {
        let Some(open) = &mut self.menus.open else {
            return;
        };
        let Some((level, _)) = open.wanted_sub.filter(|(_, wanted)| *wanted == id) else {
            return;
        };
        open.wanted_sub = None;
        if open.levels.len() != level + 1 || node.children.is_empty() {
            return;
        }
        let key = open.request.key;
        if self.push_level(node, queue) {
            self.tray.tray.send(event(key, id, MenuEvent::Opened));
        }
    }

    /// Adds a level showing the children of `node`.
    fn push_level(&mut self, node: Entry, queue: &QueueHandle<Self>) -> bool {
        let Some(open) = &mut self.menus.open else {
            return false;
        };
        let config = &self.config.menu;
        let params = Params {
            max_height: open.height,
            scale: open.scale,
            ..Params::default()
        };
        let view = menu::view(config, &node.children, params, &mut self.text);
        let Some(anchor) = anchor(config, open, open.levels.len(), node.id, view.size.1) else {
            return false;
        };
        let kind = if open.levels.is_empty() {
            Kind::Menu
        } else {
            Kind::Submenu
        };
        let place = Place {
            anchor,
            size: view.size,
            kind,
            edge: open.edge,
        };
        let globals = &self.globals;
        let (Some(compositor), Some(wm_base)) = (&globals.compositor, &globals.wm_base) else {
            return false;
        };
        let globals = popup::Globals {
            compositor,
            wm_base,
            viewporter: globals.viewporter.as_ref(),
        };
        let parent = match open.levels.last() {
            Some(level) => Parent::Popup(&level.popup),
            None => {
                let bar = self
                    .outputs
                    .iter()
                    .filter_map(|o| o.bar.as_ref())
                    .find(|b| b.id == open.request.bar);
                let Some(bar) = bar else {
                    return false;
                };
                Parent::Bar(bar.layer())
            }
        };
        let seat: Option<&wl_seat::WlSeat> = self
            .seats
            .iter()
            .find(|s| s.name == open.request.seat)
            .map(|s| &s.proxy);
        let grab = open
            .levels
            .is_empty()
            .then(|| seat.map(|seat| (seat, open.request.serial)))
            .flatten();
        self.menus.popups = self.menus.popups.wrapping_add(1);
        let id = FIRST_ID | self.menus.popups;
        let popup = Popup::new(id, place, &parent, grab, &globals, queue);
        open.levels.push(Level {
            popup,
            node,
            view,
            first: 0,
            highlight: None,
            stale_width: false,
        });
        true
    }

    /// Lays a level out again after its entries, scroll or highlight changed.
    fn relayout(&mut self, index: usize, queue: &QueueHandle<Self>) {
        let Some(open) = &mut self.menus.open else {
            return;
        };
        let config = &self.config.menu;
        let Some(level) = open.levels.get(index) else {
            return;
        };
        let params = Params {
            max_height: open.height,
            first: level.first,
            highlight: level.highlight,
            scale: open.scale,
            width: (!level.stale_width).then_some(level.view.size.0),
            ..Params::default()
        };
        let view = menu::view(config, &level.node.children, params, &mut self.text);
        let Some(anchor) = anchor(config, open, index, level.node.id, view.size.1) else {
            return self.close_levels(index);
        };
        let level = &mut open.levels[index];
        level.stale_width = false;
        let place = Place {
            anchor,
            size: view.size,
            ..level.popup.place
        };
        level.first = view.first;
        level.view = view;
        let moved = place != level.popup.place;
        if let Some(wm_base) = &self.globals.wm_base
            && moved
            && !level.popup.reposition(place, wm_base, queue)
        {
            // Too old a compositor to resize it.
            self.close_menu();
        }
    }

    fn draw_menu(&mut self, queue: &QueueHandle<Self>) {
        let (Some(open), Some(shm)) = (&mut self.menus.open, &self.globals.shm) else {
            return;
        };
        let scale = open.scale;
        for level in &mut open.levels {
            let scene = level.view.scene.clone();
            level
                .popup
                .draw(scene, scale, &mut self.text, &mut self.icons, shm, queue);
        }
    }

    /// The menu was read again: each level shows what its entry holds now.
    fn menu_changed_to(&mut self, root: Option<Entry>, queue: &QueueHandle<Self>) {
        let Some(open) = &mut self.menus.open else {
            return;
        };
        open.reading = false;
        if std::mem::take(&mut open.changed_again) {
            open.reading = true;
            self.tray.tray.send(Command::OpenMenu {
                key: open.request.key,
                id: 0,
                changed: true,
            });
        }
        let Some(root) = root else {
            return;
        };
        if root.children.is_empty() {
            return self.close_menu();
        }
        let mut keep = open.levels.len();
        for (index, level) in open.levels.iter_mut().enumerate() {
            match root.find(level.node.id) {
                Some(node) if index == 0 || node.submenu => {
                    // Some fill a submenu only when it opens: then it stays as it was.
                    if !node.children.is_empty() {
                        level.node = node.clone();
                        level.stale_width = true;
                        level.highlight = None;
                    }
                }
                _ => {
                    keep = index;
                    break;
                }
            }
        }
        self.close_levels(keep);
        let levels = self.menus.open.as_ref().map_or(0, |o| o.levels.len());
        for index in 0..levels {
            self.relayout(index, queue);
        }
    }

    /// Whether `surface` is one of the menu's, which then has the pointer.
    pub(super) fn menu_enter(&mut self, surface: &wl_surface::WlSurface, x: f64, y: f64) -> bool {
        let Some(open) = &self.menus.open else {
            return false;
        };
        let Some(level) = open
            .levels
            .iter()
            .position(|l| l.popup.surface() == surface)
        else {
            return false;
        };
        self.menus.under = Some(level);
        self.menus.scroll.stop();
        // On the way into a submenu other rows are crossed: that no longer counts.
        self.menus.stop_resting();
        self.pointer_bar = None;
        self.pointer.left();
        self.menu_motion(x, y);
        true
    }

    pub(super) fn menu_motion(&mut self, x: f64, y: f64) {
        self.menus.at = (x, y);
        let (Some(under), Some(open)) = (self.menus.under, &mut self.menus.open) else {
            return;
        };
        let Some(level) = open.levels.get_mut(under) else {
            return;
        };
        let over = match level.view.hit(x, y) {
            Some((_, Hit::Entry(index))) => Some(index),
            _ => None,
        };
        if over == level.highlight {
            return;
        }
        level.highlight = over;
        let params = Params {
            max_height: open.height,
            first: level.first,
            highlight: over,
            scale: open.scale,
            width: Some(level.view.size.0),
            ..Params::default()
        };
        level.view = menu::view(
            &self.config.menu,
            &level.node.children,
            params,
            &mut self.text,
        );
        self.menus.stop_resting();
        if let Some(index) = over {
            self.menus.resting = Some((under, index));
            let delay = Duration::from_millis(self.config.menu.submenu_delay.into());
            self.menus.delay = Some(Box::pin(self.runtime.sleep(delay)));
        }
    }

    /// The pointer left a menu: the entry whose submenu is open stays marked.
    pub(super) fn menu_leave(&mut self) {
        let (Some(under), Some(open)) = (self.menus.under.take(), &mut self.menus.open) else {
            return;
        };
        self.menus.resting = None;
        self.menus.delay = None;
        let below = open.levels.get(under + 1).map(|l| l.node.id);
        let Some(level) = open.levels.get_mut(under) else {
            return;
        };
        level.highlight = level.node.children.iter().position(|e| Some(e.id) == below);
        let params = Params {
            max_height: open.height,
            first: level.first,
            highlight: level.highlight,
            scale: open.scale,
            width: Some(level.view.size.0),
            ..Params::default()
        };
        level.view = menu::view(
            &self.config.menu,
            &level.node.children,
            params,
            &mut self.text,
        );
    }

    /// The pointer rests on an entry: its submenu opens, and any other closes.
    fn rest_on(&mut self, level: usize, index: usize) {
        let Some(open) = &self.menus.open else {
            return;
        };
        let Some(entry) = open
            .levels
            .get(level)
            .and_then(|l| l.node.children.get(index))
        else {
            return;
        };
        let (id, submenu) = (entry.id, entry.submenu && entry.enabled && entry.id != 0);
        if submenu && open.levels.get(level + 1).is_some_and(|l| l.node.id == id) {
            return;
        }
        self.close_levels(level + 1);
        if let Some(open) = &mut self.menus.open
            && submenu
            && level + 1 < crate::tray::menu::MAX_DEPTH as usize
        {
            open.wanted_sub = Some((level, id));
            let key = open.request.key;
            self.tray.tray.send(Command::OpenMenu {
                key,
                id,
                changed: false,
            });
        }
    }

    /// A button went up on the menu.
    pub(super) fn menu_click(&mut self, (serial, seat): (u32, u32), queue: &QueueHandle<Self>) {
        let (Some(under), Some(open)) = (self.menus.under, &self.menus.open) else {
            return;
        };
        let Some(level) = open.levels.get(under) else {
            return;
        };
        let (x, y) = self.menus.at;
        match level.view.hit(x, y) {
            Some((_, Hit::ScrollUp)) => self.scroll_menu(under, -SCROLL_STEP, queue),
            Some((_, Hit::ScrollDown)) => self.scroll_menu(under, SCROLL_STEP, queue),
            Some((_, Hit::Entry(index))) => {
                let Some(entry) = level.node.children.get(index) else {
                    return;
                };
                if entry.submenu {
                    self.menus.stop_resting();
                    return self.rest_on(under, index);
                }
                let id = entry.id;
                let key = open.request.key;
                let seat = self.seats.iter().find(|s| s.name == seat);
                let click = seat.map(|seat| Click {
                    serial,
                    seat: &seat.proxy,
                    surface: level.popup.surface(),
                });
                let clicked = event(key, id, MenuEvent::Clicked);
                self.activation.tray(clicked, click, queue);
                self.menus.after_click = self.end_menu();
            }
            None => {}
        }
    }

    /// The end of a pointer frame: the wheel scrolls a long menu.
    pub(super) fn menu_scrolled(&mut self) {
        let notches = self.menus.scroll.frame(self.menus.under);
        if let Some(under) = self.menus.under
            && notches != 0
        {
            self.menus.scroll_wanted = Some((under, notches * SCROLL_STEP));
        }
    }

    fn scroll_menu(&mut self, index: usize, by: i32, queue: &QueueHandle<Self>) {
        let Some(level) = self
            .menus
            .open
            .as_mut()
            .and_then(|o| o.levels.get_mut(index))
        else {
            return;
        };
        level.first = level.first.saturating_add_signed(by as isize);
        level.highlight = None;
        self.menus.stop_resting();
        self.close_levels(index + 1);
        self.relayout(index, queue);
    }
}

fn event(key: u64, id: i32, event: MenuEvent) -> Command {
    Command::MenuEvent {
        key,
        id,
        event,
        token: None,
    }
}

/// Where the level `index`, `height` high and showing the entry `id`, hangs: beside the bar, or
/// beside its row.
fn anchor(
    config: &crate::config::Menu,
    open: &Open,
    index: usize,
    id: i32,
    height: i32,
) -> Option<Rect> {
    let Some(parent) = index.checked_sub(1) else {
        return Some(open.anchor);
    };
    let parent = open.levels.get(parent)?;
    let row = parent.node.children.iter().position(|e| e.id == id)?;
    let (rect, _) = parent
        .view
        .hits
        .iter()
        .find(|(_, hit)| *hit == Hit::Entry(row))?;
    // Raised so that the first rows of the two line up.
    let inset = config.background.map_or(0, |b| b.border_width as i32) + config.padding[1] as i32;
    let top = (rect.y - inset).max(0);
    let width = parent.view.size.0;
    // Beside a bar at the bottom it grows upwards, from where its bottom belongs: as far down as
    // with its top at the row, but not below its menu, which ends at the bar.
    if open.edge == Edge::Bottom {
        let bottom = top.saturating_add(height).min(parent.view.size.1);
        return Some(Rect {
            x: 0,
            y: 0,
            width,
            height: bottom.max(1),
        });
    }
    Some(Rect {
        x: 0,
        y: top,
        width,
        height: rect.height,
    })
}
