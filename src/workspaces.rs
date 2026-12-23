//! The workspaces as the compositor tells them. No Wayland types and nothing about drawing.
//! What is told takes effect at `done`.

/// Further workspaces are not listed.
pub const MAX_WORKSPACES: usize = 64;
/// Longer names are cut off, in bytes.
pub const MAX_NAME: usize = 256;
/// Longer coordinates are cut off.
const MAX_COORDINATES: usize = 8;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Workspace {
    /// Never used again for another workspace.
    pub id: u64,
    pub name: String,
    pub coordinates: Vec<u32>,
    pub active: bool,
    pub hidden: bool,
}

#[derive(Debug, Default)]
struct Slot {
    current: Workspace,
    next: Workspace,
    /// Listed from the first `done`.
    listed: bool,
    removed: bool,
}

#[derive(Debug, Default)]
pub struct Workspaces {
    /// In the order of their announcement.
    slots: Vec<Slot>,
    last_id: u64,
    /// Advances when which workspaces there are, their names or their order change.
    epoch: u64,
}

impl Workspaces {
    /// A new workspace, not listed yet. `None` if there are too many.
    pub fn add(&mut self) -> Option<u64> {
        if self.slots.len() >= MAX_WORKSPACES {
            return None;
        }
        self.last_id += 1;
        let workspace = Workspace {
            id: self.last_id,
            ..Workspace::default()
        };
        self.slots.push(Slot {
            current: workspace.clone(),
            next: workspace,
            ..Slot::default()
        });
        Some(self.last_id)
    }

    fn next(&mut self, id: u64) -> Option<&mut Workspace> {
        self.slots
            .iter_mut()
            .find(|s| s.next.id == id)
            .map(|s| &mut s.next)
    }

    pub fn set_name(&mut self, id: u64, mut name: String) {
        if let Some(workspace) = self.next(id) {
            let mut end = MAX_NAME.min(name.len());
            while !name.is_char_boundary(end) {
                end -= 1;
            }
            name.truncate(end);
            workspace.name = name;
        }
    }

    pub fn set_coordinates(&mut self, id: u64, mut coordinates: Vec<u32>) {
        coordinates.truncate(MAX_COORDINATES);
        if let Some(workspace) = self.next(id) {
            workspace.coordinates = coordinates;
        }
    }

    pub fn set_state(&mut self, id: u64, active: bool, hidden: bool) {
        if let Some(workspace) = self.next(id) {
            (workspace.active, workspace.hidden) = (active, hidden);
        }
    }

    pub fn remove(&mut self, id: u64) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.next.id == id) {
            slot.removed = true;
        }
    }

    /// Applies what has been told. True if the list or the current workspace changed.
    pub fn done(&mut self) -> bool {
        let before = self.list().into_iter().cloned().collect::<Vec<_>>();
        self.slots.retain(|s| !s.removed);
        for slot in &mut self.slots {
            slot.listed = true;
            slot.current = slot.next.clone();
        }
        let after = self.list();
        let key = |w: &Workspace| (w.id, w.name.clone());
        let structure = !before.iter().map(key).eq(after.iter().map(|w| key(w)));
        let changed = !before.iter().eq(after);
        self.epoch += u64::from(structure);
        changed
    }

    /// Forget all, as after the manager has finished.
    pub fn clear(&mut self) {
        self.slots.clear();
        self.epoch += 1;
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// The workspaces to show, in order: by their coordinates, the last one mattering most, if
    /// all have some, else as announced.
    pub fn list(&self) -> Vec<&Workspace> {
        let mut list: Vec<&Workspace> = self
            .slots
            .iter()
            .filter(|s| s.listed && !s.current.hidden)
            .map(|s| &s.current)
            .collect();
        if list.iter().all(|w| !w.coordinates.is_empty()) {
            list.sort_by_cached_key(|w| w.coordinates.iter().rev().copied().collect::<Vec<_>>());
        }
        list
    }

    /// The active workspace, or else the first.
    pub fn current(&self) -> Option<u64> {
        let list = self.list();
        list.iter()
            .find(|w| w.active)
            .or_else(|| list.first())
            .map(|w| w.id)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Announced workspaces with these names, the first one active.
    pub(crate) fn named(names: &[&str]) -> Workspaces {
        let mut workspaces = Workspaces::default();
        for (n, name) in names.iter().enumerate() {
            let id = workspaces.add().unwrap();
            workspaces.set_name(id, (*name).to_owned());
            workspaces.set_state(id, n == 0, false);
        }
        workspaces.done();
        workspaces
    }

    fn names(workspaces: &Workspaces) -> Vec<&str> {
        workspaces.list().iter().map(|w| w.name.as_str()).collect()
    }

    #[test]
    fn nothing_takes_effect_before_done() {
        let mut workspaces = Workspaces::default();
        let a = workspaces.add().unwrap();
        workspaces.set_name(a, "a".into());
        assert!(workspaces.list().is_empty());
        assert_eq!(workspaces.current(), None);
        assert!(workspaces.done());
        assert_eq!(names(&workspaces), ["a"]);
        let epoch = workspaces.epoch();
        workspaces.set_name(a, "b".into());
        assert_eq!(names(&workspaces), ["a"]);
        assert!(workspaces.done());
        assert_eq!(names(&workspaces), ["b"]);
        assert!(workspaces.epoch() > epoch);
        // done with nothing new
        assert!(!workspaces.done());
    }

    #[test]
    fn switching_changes_no_epoch() {
        let mut workspaces = named(&["1", "2"]);
        let [a, b] = [workspaces.list()[0].id, workspaces.list()[1].id];
        assert_eq!(workspaces.current(), Some(a));
        let epoch = workspaces.epoch();
        workspaces.set_state(a, false, false);
        workspaces.set_state(b, true, false);
        assert!(workspaces.done());
        assert_eq!(workspaces.current(), Some(b));
        assert_eq!(workspaces.epoch(), epoch);
    }

    #[test]
    fn removed_and_hidden_ones_are_not_listed() {
        let mut workspaces = named(&["1", "2", "3"]);
        let first = workspaces.list()[0].id;
        let third = workspaces.list()[2].id;
        workspaces.remove(first);
        assert_eq!(names(&workspaces), ["1", "2", "3"]);
        workspaces.set_state(third, false, true);
        workspaces.done();
        assert_eq!(names(&workspaces), ["2"]);
        // none is active: the first stands in
        assert_eq!(workspaces.current(), Some(workspaces.list()[0].id));
        // events for what is gone change nothing
        workspaces.set_name(first, "x".into());
        workspaces.remove(first);
        assert!(!workspaces.done());
    }

    #[test]
    fn ordered_by_coordinates_only_if_all_have_them() {
        let mut workspaces = named(&["a", "b", "c"]);
        let ids: Vec<u64> = workspaces.list().iter().map(|w| w.id).collect();
        workspaces.set_coordinates(ids[0], vec![0, 1]);
        workspaces.set_coordinates(ids[1], vec![1, 0]);
        workspaces.done();
        assert_eq!(names(&workspaces), ["a", "b", "c"]);
        workspaces.set_coordinates(ids[2], vec![0, 0]);
        workspaces.done();
        assert_eq!(names(&workspaces), ["c", "b", "a"]);
    }

    #[test]
    fn number_and_names_are_bounded() {
        let mut workspaces = Workspaces::default();
        let ids: Vec<u64> = std::iter::from_fn(|| workspaces.add()).collect();
        assert_eq!(ids.len(), MAX_WORKSPACES);
        workspaces.set_name(ids[0], "é".repeat(MAX_NAME));
        workspaces.done();
        assert_eq!(workspaces.list()[0].name.len(), MAX_NAME);
        workspaces.clear();
        assert!(workspaces.list().is_empty());
        assert!(workspaces.add().is_some_and(|id| !ids.contains(&id)));
    }
}
