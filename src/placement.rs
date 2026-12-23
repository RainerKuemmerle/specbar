//! Puts the windows on their workspaces by what the IPC tells, and sorts the tasks into one box
//! per workspace. The two sockets are not ordered against each other: see research R4 of
//! `specs/005-workspace-taskbars`.

use std::collections::HashMap;

use crate::ipc::protocol::Tree;
use crate::windows::{Place, Task, Windows};
use crate::workspaces::Workspaces;

/// What was known when a tree was asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    /// The highest window number.
    pub windows: u64,
    /// The epoch of the workspaces.
    pub workspaces: u64,
}

/// One box of the taskbar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskBox {
    pub workspace: u64,
    pub current: bool,
    pub tasks: Vec<Task>,
    /// The task of this box that was active last, which chooses its page.
    pub anchor: Option<u64>,
}

/// What the trees of one connection have told.
#[derive(Debug, Default)]
pub struct Placement {
    /// A window of the bar has been found in a tree.
    matched: bool,
    mismatch: bool,
}

impl Placement {
    /// The connection is lost.
    pub fn reset(&mut self, windows: &mut Windows) {
        *self = Self::default();
        windows.unplace();
    }

    /// The IPC lists windows, but none is one of ours: it sees other process ids than we have.
    pub fn mismatch(&self) -> bool {
        self.mismatch
    }

    /// Takes in a tree asked for at `stamp`. `handles` are the object id and the window of each
    /// toplevel handle. A tree from before the latest workspace change is dropped, and false
    /// returned.
    pub fn apply(
        &mut self,
        tree: &Tree,
        stamp: Stamp,
        windows: &mut Windows,
        handles: impl Iterator<Item = (u32, u64)>,
        workspaces: &Workspaces,
    ) -> bool {
        if stamp.workspaces != workspaces.epoch() {
            return false;
        }
        // Equal names are told apart by their order, which is the same on both sides.
        let mut ids = HashMap::new();
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for workspace in workspaces.list() {
            let nth = seen.entry(&workspace.name).or_default();
            ids.insert((workspace.name.as_str(), *nth), workspace.id);
            *nth += 1;
        }
        let mut found = HashMap::new();
        let mut known = 0;
        for (object, window) in handles {
            // A newer handle may have the id of one that is in the tree.
            if window > stamp.windows {
                continue;
            }
            known += 1;
            let Some(placed) = tree.windows.get(&object) else {
                continue;
            };
            self.matched = true;
            let (name, nth) = &placed.workspace;
            let place = if placed.sticky {
                Place::Sticky
            } else if let Some(id) = ids.get(&(name.as_str(), *nth)) {
                Place::On(*id)
            } else {
                continue;
            };
            found.insert(window, place);
        }
        self.mismatch = !self.matched && known > 0 && tree.any_window;
        windows.place(stamp.windows, |id| found.get(&id).copied());
        true
    }
}

/// One box per workspace with its share of `tasks`. A window that is not placed yet is in none;
/// one that could not be placed, or whose workspace is gone, is in the current one.
pub fn boxes(tasks: &[Task], workspaces: &Workspaces) -> Vec<TaskBox> {
    let list = workspaces.list();
    let current = workspaces.current();
    list.iter()
        .map(|workspace| {
            let here = current == Some(workspace.id);
            let tasks: Vec<Task> = tasks
                .iter()
                .filter(|task| match task.place {
                    Place::Pending => false,
                    Place::Sticky => true,
                    Place::Unlisted => here,
                    Place::On(id) => {
                        id == workspace.id || (here && !list.iter().any(|w| w.id == id))
                    }
                })
                .cloned()
                .collect();
            let anchor = tasks
                .iter()
                .filter(|t| t.used > 0)
                .max_by_key(|t| t.used)
                .map(|t| t.window);
            TaskBox {
                workspace: workspace.id,
                current: here,
                tasks,
                anchor,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::protocol::Placed;
    use crate::windows::WindowState;
    use crate::workspaces::tests::named;

    /// The bar's side: windows, and the object id of each one's handle.
    struct Bar {
        windows: Windows,
        handles: Vec<(u32, u64)>,
        workspaces: Workspaces,
        placement: Placement,
    }

    impl Bar {
        fn new(names: &[&str]) -> Self {
            Self {
                windows: Windows::default(),
                handles: Vec::new(),
                workspaces: named(names),
                placement: Placement::default(),
            }
        }

        fn open(&mut self, object: u32) -> u64 {
            let id = self.windows.add().unwrap();
            self.windows.done(id);
            self.handles.push((object, id));
            id
        }

        fn close(&mut self, window: u64) {
            self.windows.remove(window);
            self.handles.retain(|h| h.1 != window);
        }

        fn stamp(&self) -> Stamp {
            Stamp {
                windows: self.windows.last_id(),
                workspaces: self.workspaces.epoch(),
            }
        }

        fn apply(&mut self, tree: &Tree, stamp: Stamp) -> bool {
            self.placement.apply(
                tree,
                stamp,
                &mut self.windows,
                self.handles.iter().copied(),
                &self.workspaces,
            )
        }

        /// A reply to a request made now.
        fn reply(&mut self, windows: &[(u32, &str, usize, bool)]) {
            let stamp = self.stamp();
            assert!(self.apply(&tree(windows), stamp));
        }

        fn boxes(&self) -> Vec<Vec<u64>> {
            boxes(&self.windows.tasks(), &self.workspaces)
                .iter()
                .map(|b| b.tasks.iter().map(|t| t.window).collect())
                .collect()
        }

        fn switch(&mut self, to: usize) {
            let ids: Vec<u64> = self.workspaces.list().iter().map(|w| w.id).collect();
            for (n, id) in ids.iter().enumerate() {
                self.workspaces.set_state(*id, n == to, false);
            }
            self.workspaces.done();
        }
    }

    fn tree(windows: &[(u32, &str, usize, bool)]) -> Tree {
        Tree {
            windows: windows
                .iter()
                .map(|&(object, name, nth, sticky)| {
                    let workspace = (name.to_owned(), nth);
                    (object, Placed { workspace, sticky })
                })
                .collect(),
            any_window: !windows.is_empty(),
        }
    }

    #[test]
    fn windows_go_to_their_boxes_and_sticky_ones_to_all() {
        let mut bar = Bar::new(&["1", "2", "3"]);
        let a = bar.open(10);
        let b = bar.open(11);
        let c = bar.open(12);
        // nothing is shown before it is placed
        assert!(bar.boxes().iter().all(Vec::is_empty));
        bar.reply(&[(10, "2", 0, false), (11, "3", 0, false), (12, "1", 0, true)]);
        assert_eq!(bar.boxes(), [vec![c], vec![a, c], vec![b, c]]);
        bar.reply(&[
            (10, "1", 0, false),
            (11, "3", 0, false),
            (12, "1", 0, false),
        ]);
        assert_eq!(bar.boxes(), [vec![a, c], vec![], vec![b]]);
    }

    #[test]
    fn a_tree_that_names_an_unknown_handle_places_the_others() {
        let mut bar = Bar::new(&["1", "2"]);
        let a = bar.open(10);
        bar.reply(&[(10, "1", 0, false), (99, "2", 0, false)]);
        assert_eq!(bar.boxes(), [vec![a], vec![]]);
    }

    #[test]
    fn a_window_newer_than_the_request_waits_for_the_next_reply() {
        let mut bar = Bar::new(&["1", "2"]);
        let a = bar.open(10);
        let stamp = bar.stamp();
        let b = bar.open(11);
        bar.apply(&tree(&[(10, "1", 0, false), (11, "2", 0, false)]), stamp);
        assert_eq!(bar.boxes(), [vec![a], vec![]]);
        bar.reply(&[(10, "1", 0, false), (11, "2", 0, false)]);
        assert_eq!(bar.boxes(), [vec![a], vec![b]]);
    }

    #[test]
    fn a_reused_id_is_not_given_the_old_window_s_place() {
        let mut bar = Bar::new(&["1", "2"]);
        let old = bar.open(10);
        bar.reply(&[(10, "2", 0, false)]);
        let stamp = bar.stamp();
        bar.close(old);
        let new = bar.open(10);
        // made before the old one closed
        bar.apply(&tree(&[(10, "2", 0, false)]), stamp);
        assert!(bar.boxes().iter().all(Vec::is_empty));
        bar.reply(&[(10, "1", 0, false)]);
        assert_eq!(bar.boxes(), [vec![new], vec![]]);
    }

    #[test]
    fn a_window_that_is_not_listed_is_never_lost() {
        let mut bar = Bar::new(&["1", "2"]);
        let a = bar.open(10);
        let b = bar.open(11);
        bar.reply(&[(10, "2", 0, false)]);
        // never placed: the current box, wherever that is
        assert_eq!(bar.boxes(), [vec![b], vec![a]]);
        bar.switch(1);
        assert_eq!(bar.boxes(), [vec![], vec![a, b]]);
        // placed before and now gone from the tree, as while closing: it stays
        bar.switch(0);
        bar.reply(&[(11, "1", 0, false)]);
        assert_eq!(bar.boxes(), [vec![b], vec![a]]);
    }

    #[test]
    fn equal_names_are_told_apart_by_order() {
        let mut bar = Bar::new(&["x", "y", "x"]);
        let a = bar.open(10);
        let b = bar.open(11);
        bar.reply(&[(10, "x", 1, false), (11, "x", 0, false)]);
        assert_eq!(bar.boxes(), [vec![b], vec![], vec![a]]);
    }

    #[test]
    fn a_rename_moves_nothing_and_drops_older_trees() {
        let mut bar = Bar::new(&["1", "2"]);
        let a = bar.open(10);
        bar.reply(&[(10, "2", 0, false)]);
        let stamp = bar.stamp();
        let second = bar.workspaces.list()[1].id;
        bar.workspaces.set_name(second, "work".into());
        bar.workspaces.done();
        assert!(!bar.apply(&tree(&[(10, "1", 0, false)]), stamp));
        assert_eq!(bar.boxes(), [vec![], vec![a]]);
        // a tree with a name that is not known yet: the window stays
        bar.reply(&[(10, "new", 0, false)]);
        assert_eq!(bar.boxes(), [vec![], vec![a]]);
        // the workspace goes: its windows are shown in the current box until told better
        bar.workspaces.remove(second);
        bar.workspaces.done();
        assert_eq!(bar.boxes(), [vec![a]]);
    }

    #[test]
    fn windows_that_never_match_are_a_mismatch() {
        let mut bar = Bar::new(&["1"]);
        bar.reply(&[(99, "1", 0, false)]);
        assert!(!bar.placement.mismatch(), "no window of ours");
        let a = bar.open(10);
        bar.reply(&[]);
        assert!(!bar.placement.mismatch(), "nothing listed at all");
        bar.reply(&[(99, "1", 0, false)]);
        assert!(bar.placement.mismatch());
        bar.reply(&[(10, "1", 0, false)]);
        assert!(!bar.placement.mismatch());
        // once matched, a tree without our windows is no mismatch
        bar.reply(&[(99, "1", 0, false)]);
        assert!(!bar.placement.mismatch());
        let mut windows = std::mem::take(&mut bar.windows);
        bar.placement.reset(&mut windows);
        assert_eq!(windows.get(a).unwrap().place, Place::Pending);
    }

    #[test]
    fn each_box_keeps_its_own_page() {
        let mut bar = Bar::new(&["1", "2"]);
        let ids: Vec<u64> = (10..14).map(|object| bar.open(object)).collect();
        bar.reply(&[
            (10, "1", 0, false),
            (11, "1", 0, false),
            (12, "2", 0, false),
            (13, "2", 0, false),
        ]);
        for id in [ids[1], ids[3]] {
            for activated in [true, false] {
                bar.windows.set_state(
                    id,
                    WindowState {
                        activated,
                        ..WindowState::default()
                    },
                );
                bar.windows.done(id);
            }
        }
        let anchors: Vec<_> = boxes(&bar.windows.tasks(), &bar.workspaces)
            .iter()
            .map(|b| b.anchor)
            .collect();
        assert_eq!(anchors, [Some(ids[1]), Some(ids[3])]);
    }
}
