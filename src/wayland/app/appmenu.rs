//! The application menu in the popups of [`super::menu`]: reading the applications and watching
//! for changes, the keys, the search, starting, and loading icons without holding up the bar.

use std::future::Future;
use std::pin::Pin;
use std::process::Command;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use wayland_client::QueueHandle;
use wayland_client::protocol::wl_surface;
use zruntime::{Runtime, Shared};

use super::App;
use super::menu::{Request, Search, Source, header};
use crate::appmenu::{self, Apps, Choice, Session};
use crate::asb::Asb;
use crate::desktop::Reader;
use crate::icons::Icons;
use crate::keymap::{Key, Keymap};
use crate::launcher;
use crate::layout::ItemId;
use crate::menu::{self, Params};
use crate::paint;
use crate::scene::{Op, Picture, Scene};
use crate::style::Color;
use crate::tray::menu::Entry;
use crate::watch::Files;
use crate::wayland::activation::Click;

/// Rows that the first level has at least, where there is room, for the matches of a search.
const ROWS: usize = 12;
/// Characters of what can be typed.
const MAX_QUERY: usize = 100;
/// How long icons are loaded before the loop gets its turn again.
const LOADING: Duration = Duration::from_millis(6);
/// The largest icon that [`Icons`] renders.
const MAX_ICON: u32 = 512;

/// An icon that a level shows and that is not loaded yet.
type Wanted = (String, u32, [Asb; 2], Color);

#[derive(Default)]
pub(super) struct AppMenuState {
    /// Read at the first opening, and dropped when a directory changes.
    apps: Option<Apps>,
    /// Of the applications' directories, from the first opening on.
    watch: Option<Files>,
    changed: bool,
    pub(super) keymap: Keymap,
    missing: Vec<Wanted>,
    /// Lets the loop have a turn before icons are loaded.
    pause: Option<Pin<Box<dyn Future<Output = ()>>>>,
    due: bool,
}

impl AppMenuState {
    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let mut woken = Poll::Pending;
        if let Some(watch) = &mut self.watch
            && watch.poll(cx).is_ready()
        {
            self.changed = true;
            woken = Poll::Ready(());
        }
        if let Some(pause) = &mut self.pause
            && pause.as_mut().poll(cx).is_ready()
        {
            self.pause = None;
            self.due = true;
            woken = Poll::Ready(());
        }
        woken
    }

    /// The applications are read again when the menu is next opened.
    pub(super) fn forget(&mut self) {
        self.apps = None;
    }

    /// Lets the loop have a turn, after which icons are loaded. Only once all is drawn, as for
    /// the keyboard's repeat.
    pub(super) fn arm(&mut self, runtime: &Runtime<Shared>) {
        if !self.missing.is_empty() && self.pause.is_none() && !self.due {
            self.pause = Some(Box::pin(runtime.sleep(Duration::from_millis(1))));
        }
    }

    /// Takes the icons that are not loaded yet out of `scene`, to be loaded in the next turns.
    pub(super) fn defer_icons(&mut self, scene: &mut Scene, scale: u32, icons: &Icons) {
        scene.retain(|op| {
            let Op::Image {
                rect,
                picture: Picture::Named { name, .. },
                adjust,
                color,
            } = op
            else {
                return true;
            };
            let side = paint::icon_side(*rect, scale);
            if side == 0 || side > MAX_ICON || icons.cached(name, side, *adjust, *color) {
                return true;
            }
            self.missing.push((name.to_string(), side, *adjust, *color));
            false
        });
    }
}

impl App {
    pub(super) fn app_menu_open(&self) -> bool {
        self.menus
            .open
            .as_ref()
            .is_some_and(|o| o.request.source == Source::Apps)
    }

    /// A click on the button that has the menu.
    pub(super) fn open_app_menu(
        &mut self,
        bar: u32,
        item: ItemId,
        (serial, seat): (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        if self.globals.wm_base.is_none() {
            return;
        }
        self.close_menu();
        self.read_apps();
        let root = self.app_tree("");
        let request = Request {
            source: Source::Apps,
            bar,
            serial,
            seat,
        };
        self.open_popups(request, root, |id| id == item, queue);
    }

    /// The size of the first level, which it keeps: that of the categories, or more for the
    /// matches of a search.
    pub(super) fn app_search_size(&mut self, root: &Entry, room: i32, scale: u32) -> Search {
        let width = i32::try_from(self.config.app_menu.width).unwrap_or(i32::MAX);
        let params = Params {
            max_height: room,
            scale,
            width: Some(width),
            header: Some(header("", &self.words)),
            ..Params::default()
        };
        let mut height = |entries: &[Entry]| {
            menu::view(&self.config.menu, entries, params, &mut self.text)
                .size
                .1
        };
        let rows = vec![Entry::default(); ROWS];
        Search {
            query: String::new(),
            width,
            height: height(&root.children).max(height(&rows)),
        }
    }

    fn read_apps(&mut self) {
        if self.app_menu.apps.is_some() {
            return;
        }
        // Watched before they are read, so that no change falls between.
        let dirs = appmenu::directories();
        let watch = self.app_menu.watch.get_or_insert_with(|| {
            Files::directories(&self.runtime, dirs.clone(), "the applications")
        });
        let (apps, read) = Apps::read(&dirs, &Reader::from_env(self.words.desktop_locale()));
        watch.set_directories(read);
        self.app_menu.apps = Some(apps);
    }

    fn session(&self) -> Vec<Session> {
        Session::ALL
            .into_iter()
            .filter(|s| self.session_command(*s).is_some())
            .collect()
    }

    fn session_command(&self, which: Session) -> Option<&str> {
        let config = &self.config.app_menu;
        match which {
            Session::Lock => &config.lock_command,
            Session::LogOut => &config.logout_command,
            Session::Suspend => &config.suspend_command,
            Session::Restart => &config.restart_command,
            Session::ShutDown => &config.shutdown_command,
        }
        .as_deref()
    }

    /// The entries of the first level while `query` is typed.
    fn app_tree(&mut self, query: &str) -> Entry {
        let session = self.session();
        let Some(apps) = &self.app_menu.apps else {
            return Entry::default();
        };
        if !query.trim().is_empty() {
            return apps.search(query, &self.words);
        }
        let icons = &mut self.icons;
        // Of what would do, what the icon theme has, if anything.
        apps.tree(&session, &self.words, |names| {
            names
                .iter()
                .flat_map(|name| [(*name).to_owned(), format!("{name}-symbolic")])
                .find(|name| icons.has(name))
                .unwrap_or_default()
        })
    }

    pub(super) fn app_menu_closed(&mut self) {
        self.app_menu.keymap.release();
        self.app_menu.missing.clear();
        self.app_menu.pause = None;
        self.app_menu.due = false;
        self.repeat.stop();
    }

    /// Takes up changes on the disk and loads some icons.
    pub(super) fn update_app_menu(&mut self, queue: &QueueHandle<Self>) {
        if std::mem::take(&mut self.app_menu.changed) {
            self.app_menu.apps = None;
            if self.app_menu_open() {
                self.refresh_app_menu(queue);
            }
        }
        if std::mem::take(&mut self.app_menu.due) {
            let start = Instant::now();
            while let Some((name, side, adjust, color)) = self.app_menu.missing.pop() {
                self.icons.get(&name, side, adjust, color);
                if start.elapsed() >= LOADING {
                    break;
                }
            }
        }
        // Drawing says again what is missing.
        self.app_menu.missing.clear();
    }

    /// The applications have changed under an open menu: it shows the new ones.
    fn refresh_app_menu(&mut self, queue: &QueueHandle<Self>) {
        self.read_apps();
        let Some(search) = self.menus.open.as_ref().and_then(|o| o.search.as_ref()) else {
            return;
        };
        let query = search.query.clone();
        let root = self.app_tree(&query);
        let Some(open) = &mut self.menus.open else {
            return;
        };
        let mut keep = open.levels.len().min(1);
        if let Some(category) = open.levels.get(1).map(|l| l.node.id)
            && let Some(node) = root.children.iter().find(|e| e.id == category)
        {
            open.levels[1].node = node.clone();
            keep = 2;
        }
        self.close_levels(keep);
        let Some(open) = &mut self.menus.open else {
            return;
        };
        if let Some(level) = open.levels.first_mut() {
            level.node = root;
        }
        for level in &mut open.levels {
            level.highlight = None;
            level.stale_width = true;
        }
        for index in 0..keep {
            self.relayout(index, queue);
        }
        self.menus.stop_resting();
    }

    /// The pointer rests on an entry, or clicked a category: its submenu opens, any other closes.
    pub(super) fn app_rest_on(&mut self, level: usize, index: usize, queue: &QueueHandle<Self>) {
        let Some(open) = &self.menus.open else {
            return;
        };
        let entry = open
            .levels
            .get(level)
            .and_then(|l| l.node.children.get(index))
            .filter(|e| e.submenu);
        if let Some(entry) = entry
            && open
                .levels
                .get(level + 1)
                .is_some_and(|l| l.node.id == entry.id)
        {
            return;
        }
        let entry = entry.cloned();
        self.close_levels(level + 1);
        if let Some(entry) = entry {
            self.push_level(entry, queue);
        }
    }

    /// The entry `id` was chosen: it starts, and the menu closes.
    pub(super) fn app_choose(
        &mut self,
        id: i32,
        (serial, seat): (u32, u32),
        surface: wl_surface::WlSurface,
        queue: &QueueHandle<Self>,
    ) {
        let Some(apps) = &self.app_menu.apps else {
            return;
        };
        let command = match apps.choice(id) {
            Some(Choice::Start(application)) => {
                launcher::command(application, &self.config.launcher.terminal)
            }
            Some(Choice::Session(which)) => {
                let Some(line) = self.session_command(which) else {
                    return;
                };
                let mut command = Command::new("sh");
                command.arg("-c").arg(line);
                launcher::set_token(&mut command, None);
                command
            }
            None => return,
        };
        let seat = self.seats.iter().find(|s| s.name == seat);
        let click = seat.map(|seat| Click {
            serial,
            seat: &seat.proxy,
            surface: &surface,
        });
        self.activation.launch(command, click, queue);
        self.close_menu();
    }

    /// A key on the open menu.
    pub(super) fn app_key(&mut self, key: Key, input: (u32, u32), queue: &QueueHandle<Self>) {
        let Some(open) = &self.menus.open else {
            return;
        };
        let depth = open.levels.len();
        // The deepest level that has something marked, or else the deepest.
        let at = open
            .levels
            .iter()
            .rposition(|l| l.highlight.is_some())
            .unwrap_or(depth.saturating_sub(1));
        let Some(level) = open.levels.get(at) else {
            return;
        };
        let choices: Vec<usize> = (0..level.node.children.len())
            .filter(|i| level.node.children[*i].enabled && !level.node.children[*i].separator)
            .collect();
        let now = level
            .highlight
            .and_then(|h| choices.iter().position(|i| *i == h));
        let page = level.view.count.saturating_sub(1).max(1);
        let entry = now.and_then(|n| level.node.children.get(choices[n]));
        let chosen = entry.map(|e| (e.id, e.submenu));
        let surface = level.popup.surface().clone();
        let query = open.search.as_ref().map(|s| s.query.clone());
        let mut query = query.unwrap_or_default();
        // The pointer resting somewhere must not undo what the keys do.
        self.menus.stop_resting();
        let last = choices.len().saturating_sub(1);
        let target = match key {
            Key::Text(text) => {
                query.extend(text.chars().take(MAX_QUERY - query.chars().count()));
                return self.set_query(query);
            }
            Key::Backspace => {
                return if query.pop().is_some() {
                    self.set_query(query);
                };
            }
            Key::Clear => {
                return if !query.is_empty() {
                    self.set_query(String::new());
                };
            }
            Key::Escape => {
                if depth > 1 {
                    self.close_levels(depth - 1);
                } else if !query.is_empty() {
                    self.set_query(String::new());
                } else {
                    self.close_menu();
                }
                return;
            }
            Key::Enter => {
                return match chosen {
                    Some((_, true)) => self.enter_submenu(at, queue),
                    Some((id, false)) => self.app_choose(id, input, surface, queue),
                    None => {}
                };
            }
            Key::Right => {
                return if chosen.is_some_and(|c| c.1) {
                    self.enter_submenu(at, queue);
                };
            }
            Key::Left => {
                if depth > 1 {
                    self.close_levels(at.max(1));
                }
                return;
            }
            // Around the ends.
            Key::Up => now.map_or(last, |n| n.checked_sub(1).unwrap_or(last)),
            Key::Down => now.map_or(0, |n| if n < last { n + 1 } else { 0 }),
            Key::PageUp => now.unwrap_or(0).saturating_sub(page),
            Key::PageDown => (now.unwrap_or(0) + page).min(last),
            Key::Home => 0,
            Key::End => last,
        };
        if let Some(index) = choices.get(target) {
            self.mark(at, *index);
        }
    }

    /// Opens the submenu of what is marked on level `at`, with its first entry marked.
    fn enter_submenu(&mut self, at: usize, queue: &QueueHandle<Self>) {
        let Some(index) = self
            .menus
            .open
            .as_ref()
            .and_then(|o| o.levels.get(at)?.highlight)
        else {
            return;
        };
        self.app_rest_on(at, index, queue);
        if self
            .menus
            .open
            .as_ref()
            .is_some_and(|o| o.levels.len() == at + 2)
        {
            self.mark(at + 1, 0);
        }
    }

    /// Marks the entry `index` of level `at`, scrolls it into sight and closes what is below.
    fn mark(&mut self, at: usize, index: usize) {
        self.close_levels(at + 1);
        // The rows differ a little in height, so this may take more than one step.
        for _ in 0..4 {
            let Some(level) = self.menus.open.as_mut().and_then(|o| o.levels.get_mut(at)) else {
                return;
            };
            level.highlight = Some(index);
            self.redraw_level(at);
            let Some(level) = self.menus.open.as_mut().and_then(|o| o.levels.get_mut(at)) else {
                return;
            };
            let (first, count) = (level.view.first, level.view.count);
            level.first = if index < first {
                index
            } else if index >= first + count {
                first + (index + 1 - first - count)
            } else {
                level.first = first;
                return;
            };
        }
        self.redraw_level(at);
    }

    fn set_query(&mut self, query: String) {
        self.close_levels(1);
        let root = self.app_tree(&query);
        let Some(open) = &mut self.menus.open else {
            return;
        };
        let (Some(search), Some(level)) = (&mut open.search, open.levels.first_mut()) else {
            return;
        };
        let first = root.children.iter().position(|e| e.enabled && !e.separator);
        level.highlight = first.filter(|_| !query.trim().is_empty());
        level.node = root;
        level.first = 0;
        search.query = query;
        self.redraw_level(0);
    }
}
