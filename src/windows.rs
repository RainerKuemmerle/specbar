//! The open windows as the compositor tells them, and the tasks to show for them. No Wayland
//! types and nothing about drawing, so that any box can show any part of the list.

use std::rc::Rc;

/// Further windows are not listed.
pub const MAX_WINDOWS: usize = 256;
/// Longer strings are cut off, in bytes.
pub const MAX_TITLE: usize = 1024;
pub const MAX_APP_ID: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowState {
    pub maximized: bool,
    pub minimized: bool,
    pub activated: bool,
}

/// The workspace a window is on, as far as is known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// Nothing that should know the window has been told yet.
    #[default]
    Pending,
    /// Asked, and not told: it goes to the current workspace.
    Unlisted,
    /// Shown on all workspaces.
    Sticky,
    /// On the workspace with this identity.
    On(u64),
}

#[derive(Debug, Default)]
pub struct Window {
    /// Never used again for another window. Higher for a newer one.
    pub id: u64,
    pub app_id: String,
    pub title: String,
    pub state: WindowState,
    /// Such as the window of a dialog.
    pub parent: Option<u64>,
    /// The icon name; empty for the generic one.
    pub icon: Rc<str>,
    pub place: Place,
    /// Higher for a window that was the active task later; zero if never.
    used: u64,
    /// Shown from the first `done`.
    listed: bool,
    pending: Pending,
}

/// What has been told since the last `done`.
#[derive(Debug, Default)]
struct Pending {
    app_id: Option<String>,
    title: Option<String>,
    state: Option<WindowState>,
    parent: Option<Option<u64>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskState {
    Normal,
    Active,
    Minimized,
}

/// One entry of a taskbar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub window: u64,
    pub icon: Rc<str>,
    pub state: TaskState,
    pub place: Place,
    /// Higher for a task that was active later; zero if never.
    pub used: u64,
}

#[derive(Debug, Default)]
pub struct Windows {
    /// In the order of their appearance.
    list: Vec<Window>,
    last_id: u64,
    /// The task that was active most recently.
    last_active: Option<u64>,
    last_use: u64,
}

/// At most `max` bytes, cut between characters.
fn bounded(mut text: String, max: usize) -> String {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text
}

impl Windows {
    /// A new window, not listed yet. `None` if there are too many.
    pub fn add(&mut self) -> Option<u64> {
        if self.list.len() >= MAX_WINDOWS {
            return None;
        }
        self.last_id += 1;
        self.list.push(Window {
            id: self.last_id,
            ..Window::default()
        });
        Some(self.last_id)
    }

    pub fn get(&self, id: u64) -> Option<&Window> {
        self.list.iter().find(|w| w.id == id)
    }

    /// The highest number given to a window yet.
    pub fn last_id(&self) -> u64 {
        self.last_id
    }

    /// Takes in what is known of the windows up to `known`. A window of which `found` says
    /// nothing keeps its place, or is unlisted if it had none. Later windows are left alone.
    pub fn place(&mut self, known: u64, found: impl Fn(u64) -> Option<Place>) {
        for window in self.list.iter_mut().filter(|w| w.id <= known) {
            match found(window.id) {
                Some(place) => window.place = place,
                None if window.place == Place::Pending => window.place = Place::Unlisted,
                None => {}
            }
        }
    }

    /// Nothing is known of any window's place any more.
    pub fn unplace(&mut self) {
        for window in &mut self.list {
            window.place = Place::Pending;
        }
    }

    fn get_mut(&mut self, id: u64) -> Option<&mut Window> {
        self.list.iter_mut().find(|w| w.id == id)
    }

    pub fn set_app_id(&mut self, id: u64, app_id: String) {
        if let Some(window) = self.get_mut(id) {
            window.pending.app_id = Some(bounded(app_id, MAX_APP_ID));
        }
    }

    pub fn set_title(&mut self, id: u64, title: String) {
        if let Some(window) = self.get_mut(id) {
            // A cut title says so, in its tooltip.
            window.pending.title = Some(if title.len() > MAX_TITLE {
                bounded(title, MAX_TITLE - '…'.len_utf8()) + "…"
            } else {
                title
            });
        }
    }

    pub fn set_state(&mut self, id: u64, state: WindowState) {
        if let Some(window) = self.get_mut(id) {
            window.pending.state = Some(state);
        }
    }

    pub fn set_parent(&mut self, id: u64, parent: Option<u64>) {
        if let Some(window) = self.get_mut(id) {
            window.pending.parent = Some(parent.filter(|p| *p != id));
        }
    }

    /// Applies what has been told. True if the window needs an icon: it is new, or its
    /// application id has changed.
    pub fn done(&mut self, id: u64) -> bool {
        let Some(window) = self.get_mut(id) else {
            return false;
        };
        let pending = std::mem::take(&mut window.pending);
        let mut needs_icon = !window.listed;
        window.listed = true;
        if let Some(app_id) = pending.app_id {
            needs_icon |= app_id != window.app_id;
            window.app_id = app_id;
        }
        if let Some(title) = pending.title {
            window.title = title;
        }
        if let Some(state) = pending.state {
            window.state = state;
        }
        if let Some(parent) = pending.parent {
            window.parent = parent;
        }
        self.remember_active();
        needs_icon
    }

    pub fn set_icon(&mut self, id: u64, icon: Rc<str>) {
        if let Some(window) = self.get_mut(id) {
            window.icon = icon;
        }
    }

    pub fn ids(&self) -> Vec<u64> {
        self.list.iter().map(|w| w.id).collect()
    }

    pub fn remove(&mut self, id: u64) {
        self.list.retain(|w| w.id != id);
        for window in &mut self.list {
            if window.parent == Some(id) {
                window.parent = None;
            }
            if window.pending.parent == Some(Some(id)) {
                window.pending.parent = Some(None);
            }
        }
        self.remember_active();
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.last_active = None;
    }

    pub fn last_active(&self) -> Option<u64> {
        self.last_active
    }

    /// The window whose task stands for `window`: its furthest listed ancestor, or itself.
    fn root<'a>(&'a self, window: &'a Window) -> &'a Window {
        let mut root = window;
        for _ in 0..self.list.len() {
            match root.parent.and_then(|p| self.get(p)).filter(|p| p.listed) {
                Some(parent) => root = parent,
                None => return root,
            }
        }
        // A loop of parents: nothing to fold into.
        window
    }

    fn remember_active(&mut self) {
        let active = self
            .list
            .iter()
            .find(|w| w.listed && w.state.activated)
            .map(|w| self.root(w).id);
        if let Some(id) = active {
            if self.last_active != active {
                self.last_use += 1;
                let used = self.last_use;
                if let Some(window) = self.get_mut(id) {
                    window.used = used;
                }
            }
            self.last_active = active;
        } else if self.last_active.is_some_and(|id| self.get(id).is_none()) {
            self.last_active = None;
        }
    }

    /// The tasks, ordered by application and then by age.
    pub fn tasks(&self) -> Vec<Task> {
        let listed = || self.list.iter().filter(|w| w.listed);
        let active: Vec<u64> = listed()
            .filter(|w| w.state.activated)
            .map(|w| self.root(w).id)
            .collect();
        let mut tasks: Vec<&Window> = listed().filter(|w| self.root(w).id == w.id).collect();
        tasks.sort_by_cached_key(|w| (w.app_id.to_lowercase(), w.id));
        tasks
            .into_iter()
            .map(|w| Task {
                window: w.id,
                icon: Rc::clone(&w.icon),
                place: w.place,
                used: w.used,
                state: if active.contains(&w.id) {
                    TaskState::Active
                } else if w.state.minimized {
                    TaskState::Minimized
                } else {
                    TaskState::Normal
                },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(windows: &mut Windows, app_id: &str) -> u64 {
        let id = windows.add().unwrap();
        windows.set_app_id(id, app_id.to_owned());
        windows.done(id);
        id
    }

    fn order(windows: &Windows) -> Vec<u64> {
        windows.tasks().iter().map(|t| t.window).collect()
    }

    fn state(windows: &mut Windows, id: u64, minimized: bool, activated: bool) {
        windows.set_state(
            id,
            WindowState {
                minimized,
                activated,
                ..WindowState::default()
            },
        );
        windows.done(id);
    }

    #[test]
    fn ordered_by_application_then_age_whatever_the_title() {
        let mut windows = Windows::default();
        let b = open(&mut windows, "beta");
        let a1 = open(&mut windows, "Alpha");
        let none = open(&mut windows, "");
        let a2 = open(&mut windows, "alpha");
        assert_eq!(order(&windows), [none, a1, a2, b]);
        windows.set_title(b, "aaa".into());
        windows.set_title(a2, "0".into());
        assert!(!windows.done(b));
        assert!(!windows.done(a2));
        assert_eq!(order(&windows), [none, a1, a2, b]);
        // a new application id moves it, and it needs another icon
        windows.set_app_id(b, "aardvark".into());
        assert!(windows.done(b));
        assert_eq!(order(&windows), [none, b, a1, a2]);
    }

    #[test]
    fn nothing_shows_before_done() {
        let mut windows = Windows::default();
        let a = windows.add().unwrap();
        windows.set_app_id(a, "a".into());
        assert!(windows.tasks().is_empty());
        assert!(windows.done(a));
        let before = windows.tasks();
        state(&mut windows, a, true, false);
        assert_eq!(windows.tasks()[0].state, TaskState::Minimized);
        assert_eq!(before[0].state, TaskState::Normal);
        // events for windows that are gone change nothing
        windows.remove(a);
        windows.set_title(a, "x".into());
        windows.set_parent(a, Some(a));
        assert!(!windows.done(a));
        assert!(windows.tasks().is_empty());
    }

    #[test]
    fn strings_and_the_number_of_windows_are_bounded() {
        let mut windows = Windows::default();
        let a = windows.add().unwrap();
        windows.set_app_id(a, "é".repeat(MAX_APP_ID));
        windows.set_title(a, "€".repeat(MAX_TITLE));
        windows.done(a);
        let window = windows.get(a).unwrap();
        assert_eq!(window.app_id.len(), MAX_APP_ID);
        assert_eq!(window.title.len(), MAX_TITLE / 3 * 3);
        assert!(window.title.ends_with("€…"));
        for _ in 1..MAX_WINDOWS {
            assert!(windows.add().is_some());
        }
        assert!(windows.add().is_none());
        windows.remove(a);
        assert!(windows.add().is_some_and(|id| id != a));
        windows.clear();
        assert!(windows.tasks().is_empty());
    }

    #[test]
    fn a_child_is_folded_into_its_parent() {
        let mut windows = Windows::default();
        let a = open(&mut windows, "a");
        let dialog = open(&mut windows, "a");
        windows.set_parent(dialog, Some(a));
        windows.done(dialog);
        let nested = open(&mut windows, "z");
        windows.set_parent(nested, Some(dialog));
        windows.done(nested);
        assert_eq!(order(&windows), [a]);
        state(&mut windows, nested, false, true);
        assert_eq!(windows.tasks()[0].state, TaskState::Active);
        assert_eq!(windows.last_active(), Some(a));
        // without its parent a child stands for itself
        windows.remove(a);
        assert_eq!(order(&windows), [dialog]);
        assert_eq!(windows.last_active(), Some(dialog));
        // an unlisted parent does not hide its child
        let unlisted = windows.add().unwrap();
        windows.set_parent(dialog, Some(unlisted));
        windows.done(dialog);
        assert_eq!(order(&windows), [dialog]);
    }

    #[test]
    fn loops_of_parents_hide_nothing() {
        let mut windows = Windows::default();
        let a = open(&mut windows, "a");
        let b = open(&mut windows, "b");
        for (child, parent) in [(a, b), (b, a)] {
            windows.set_parent(child, Some(parent));
            windows.done(child);
        }
        assert_eq!(order(&windows), [a, b]);
        windows.set_parent(a, Some(a));
        windows.done(a);
        assert_eq!(order(&windows), [a]);
    }

    #[test]
    fn places_are_given_to_known_windows_only() {
        let mut windows = Windows::default();
        let a = open(&mut windows, "a");
        let b = open(&mut windows, "b");
        let known = windows.last_id();
        let later = open(&mut windows, "c");
        let places = |w: &Windows| w.tasks().iter().map(|t| t.place).collect::<Vec<_>>();
        windows.place(known, |id| (id != b).then_some(Place::On(7)));
        assert_eq!(
            places(&windows),
            [Place::On(7), Place::Unlisted, Place::Pending]
        );
        // silence moves nothing that has a place
        windows.place(later, |id| (id == b).then_some(Place::Sticky));
        assert_eq!(
            places(&windows),
            [Place::On(7), Place::Sticky, Place::Unlisted]
        );
        windows.unplace();
        assert_eq!(places(&windows), [Place::Pending; 3]);
        assert_eq!(windows.get(a).unwrap().place, Place::Pending);
    }

    #[test]
    fn use_is_stamped_in_order() {
        let mut windows = Windows::default();
        let a = open(&mut windows, "a");
        let b = open(&mut windows, "b");
        let used = |w: &Windows| w.tasks().iter().map(|t| t.used).collect::<Vec<_>>();
        assert_eq!(used(&windows), [0, 0]);
        state(&mut windows, b, false, true);
        state(&mut windows, b, false, false);
        state(&mut windows, a, false, true);
        assert_eq!(used(&windows), [2, 1]);
        // still active: no new stamp, so nothing to redraw
        state(&mut windows, a, false, true);
        assert_eq!(used(&windows), [2, 1]);
    }

    #[test]
    fn the_last_active_task_is_remembered() {
        let mut windows = Windows::default();
        let a = open(&mut windows, "a");
        let b = open(&mut windows, "b");
        state(&mut windows, b, false, true);
        state(&mut windows, b, true, false);
        assert_eq!(windows.last_active(), Some(b));
        state(&mut windows, a, false, true);
        assert_eq!(windows.last_active(), Some(a));
        windows.remove(a);
        assert_eq!(windows.last_active(), None);
    }
}
