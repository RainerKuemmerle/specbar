//! The workspace indicator: the cells it shows, the grid they stand in and the workspaces asked
//! for. No Wayland types and nothing about drawing.

use crate::config::Label;
use crate::tooltip;
use crate::windows::{Place, Task};
use crate::workspaces::Workspaces;

/// Of a name on a cell, in characters.
const MAX_LABEL: usize = 32;
/// Cells do not shrink below this, unless configured smaller.
pub const MIN_CELL: i32 = 10;
/// More requests without an answer than this are forgotten.
const MAX_ASKED: usize = 64;

/// One workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub workspace: u64,
    /// Empty for none.
    pub label: String,
    pub current: bool,
    /// A window is known to be on it.
    pub occupied: bool,
}

/// `name` as one line that is safe to show, or `None` if nothing of it can be seen.
pub fn clean(name: &str) -> Option<String> {
    let (line, _) = tooltip::prepare(&tooltip::one_line(name, MAX_LABEL))?;
    Some(line)
}

/// One cell per listed workspace. Only windows placed on a workspace count: one on all of them
/// would mark every cell, and one not placed could be anywhere.
pub fn cells(workspaces: &Workspaces, tasks: &[Task], label: Label) -> Vec<Cell> {
    let current = workspaces.current();
    workspaces
        .list()
        .iter()
        .enumerate()
        .map(|(n, workspace)| {
            let number = || (n + 1).to_string();
            Cell {
                workspace: workspace.id,
                label: match label {
                    Label::Number => number(),
                    Label::Name => clean(&workspace.name).unwrap_or_else(number),
                    Label::None => String::new(),
                },
                current: current == Some(workspace.id),
                occupied: tasks.iter().any(|t| t.place == Place::On(workspace.id)),
            }
        })
        .collect()
}

/// What the grid is to hold and the room it has, in the bar's frame: `across` it and `along` it.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub horizontal: bool,
    pub count: usize,
    /// The position of the current workspace.
    pub current: usize,
    /// The configured rows or columns of the screen; 0 for none, and at most one is not.
    pub rows: u32,
    pub columns: u32,
    pub across: i32,
    pub along: i32,
    /// Of one cell, as configured.
    pub cell_across: i32,
    pub cell_along: i32,
    /// What cells do not shrink below.
    pub min_across: i32,
    pub min_along: i32,
    pub spacing: i32,
}

/// Where the cells stand. A line is a row of a vertical bar or a column of a horizontal one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grid {
    /// Cells across the bar, in each line.
    pub across: usize,
    pub cell_across: i32,
    pub cell_along: i32,
    spacing: i32,
    /// The lines shown: of the page with the current workspace, if not all fit.
    first_line: usize,
    lines: usize,
    horizontal: bool,
    /// Screen columns, which give the reading order.
    columns: usize,
}

impl Grid {
    pub fn new(room: Room) -> Option<Self> {
        let count = room.count;
        if count == 0 || room.across <= 0 || room.along <= 0 {
            return None;
        }
        let up = |a: usize, b: usize| a.div_ceil(b.max(1));
        let spacing = room.spacing.max(0);
        // Screen columns and rows as configured.
        let given = |n: u32| (n as usize).clamp(1, count);
        let (columns, rows) = match (room.columns, room.rows) {
            (0, 0) if room.horizontal => (count, 1),
            (0, 0) => (1, count),
            (0, rows) => (up(count, given(rows)), given(rows)),
            (columns, _) => (given(columns), up(count, given(columns))),
        };
        let wanted = if room.horizontal { rows } else { columns };
        let min_across = room.min_across.min(room.cell_across).max(1);
        let fit = (room.across.saturating_add(spacing) / (min_across + spacing)).max(1) as usize;
        let across = wanted.min(fit);
        let lines = up(count, across);
        let columns = match (across == wanted, room.horizontal) {
            (true, _) => columns,
            (false, true) => lines,
            (false, false) => across,
        };
        let gaps = |n: usize| spacing.saturating_mul(n as i32 - 1);
        let cell_across = room
            .cell_across
            .min((room.across - gaps(across)) / across as i32)
            .max(1);
        let mut cell_along = room
            .cell_along
            .min(room.along.saturating_sub(gaps(lines)) / lines as i32);
        let min_along = room.min_along.min(room.cell_along).max(1);
        let mut shown = lines;
        if cell_along < min_along {
            cell_along = min_along;
            let fit = room.along.saturating_add(spacing) / (min_along + spacing);
            shown = (fit.max(1) as usize).min(lines);
        }
        let mut grid = Self {
            across,
            cell_across,
            cell_along,
            spacing,
            first_line: 0,
            lines: shown,
            horizontal: room.horizontal,
            columns,
        };
        grid.first_line = grid.line_and_place(room.current.min(count - 1)).0 / shown * shown;
        Some(grid)
    }

    /// Cells fill the screen's rows from left to right, whichever way the bar runs.
    fn line_and_place(&self, index: usize) -> (usize, usize) {
        let (column, row) = (index % self.columns, index / self.columns);
        if self.horizontal {
            (column, row)
        } else {
            (row, column)
        }
    }

    /// From the start of the grid across and along the bar to the cell, if it is shown.
    pub fn cell(&self, index: usize) -> Option<(i32, i32)> {
        let (line, place) = self.line_and_place(index);
        let line = line
            .checked_sub(self.first_line)
            .filter(|l| *l < self.lines)?;
        Some((
            place as i32 * (self.cell_across + self.spacing),
            line as i32 * (self.cell_along + self.spacing),
        ))
    }

    /// The whole grid, across and along.
    pub fn size(&self) -> (i32, i32) {
        let of = |n: usize, cell: i32| n as i32 * (cell + self.spacing) - self.spacing;
        (
            of(self.across, self.cell_across),
            of(self.lines, self.cell_along),
        )
    }
}

/// The workspaces asked for that the compositor has not reported yet, so that a wheel that turns
/// faster than it answers still gets as far. See research R1.
#[derive(Debug, Default)]
pub struct Asked {
    pending: Vec<u64>,
    /// The current workspace as last reported.
    current: Option<u64>,
}

impl Asked {
    /// `id` has been asked for.
    pub fn ask(&mut self, id: u64) {
        if self.pending.len() >= MAX_ASKED {
            self.pending.remove(0);
        }
        self.pending.push(id);
    }

    /// The workspace `notches` after the one last asked for, or else the current one, stopping
    /// at the ends of `list`. `None` if that is where it already is.
    pub fn step(&mut self, list: &[u64], notches: i32) -> Option<u64> {
        let base = self.pending.last().copied().or(self.current)?;
        let at = list.iter().position(|id| *id == base)?;
        let last = list.len() - 1;
        let to = at.saturating_add_signed(notches as isize).min(last);
        let id = *list.get(to).filter(|_| to != at)?;
        self.ask(id);
        Some(id)
    }

    /// The compositor reports `current` and `list`.
    pub fn told(&mut self, current: Option<u64>, list: &[u64]) {
        self.pending.retain(|id| list.contains(id));
        if current == self.current {
            return;
        }
        self.current = current;
        match self.pending.iter().position(|id| Some(*id) == current) {
            Some(at) => drop(self.pending.drain(..=at)),
            // Switched by other means.
            None => self.pending.clear(),
        }
    }

    /// Count from the current workspace again.
    pub fn forget(&mut self) {
        self.pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::tests::named;

    fn room(horizontal: bool, count: usize) -> Room {
        Room {
            horizontal,
            count,
            current: 0,
            rows: 0,
            columns: 0,
            across: 34,
            along: 800,
            cell_across: 24,
            cell_along: 20,
            min_across: MIN_CELL,
            min_along: MIN_CELL,
            spacing: 1,
        }
    }

    fn places(grid: &Grid, count: usize) -> Vec<(i32, i32)> {
        (0..count).filter_map(|i| grid.cell(i)).collect()
    }

    #[test]
    fn cells_follow_the_bar_by_default() {
        let grid = Grid::new(room(false, 3)).unwrap();
        assert_eq!(places(&grid, 3), [(0, 0), (0, 21), (0, 42)]);
        assert_eq!(grid.size(), (24, 62));
        let grid = Grid::new(room(true, 3)).unwrap();
        assert_eq!(places(&grid, 3), [(0, 0), (0, 21), (0, 42)]);
        assert!(Grid::new(room(false, 0)).is_none());
    }

    #[test]
    fn rows_and_columns_are_those_of_the_screen() {
        for (rows, columns) in [(2, 0), (0, 2)] {
            for horizontal in [false, true] {
                let grid = Grid::new(Room {
                    rows,
                    columns,
                    ..room(horizontal, 4)
                })
                .unwrap();
                assert_eq!((grid.across, grid.cell_across), (2, 16));
                // (across, along) of the second cell: to its right on the screen
                let second = grid.cell(1).unwrap();
                let want = if horizontal { (0, 21) } else { (17, 0) };
                assert_eq!(second, want, "{rows} {horizontal}");
            }
        }
        // five in two rows are three columns
        let grid = Grid::new(Room {
            rows: 2,
            ..room(true, 5)
        })
        .unwrap();
        assert_eq!(grid.cell(3), Some((17, 0)));
        // no more than there are workspaces
        let grid = Grid::new(Room {
            columns: 9,
            ..room(false, 2)
        })
        .unwrap();
        assert_eq!(grid.across, 2);
    }

    #[test]
    fn a_narrow_bar_shrinks_the_cells_then_takes_fewer() {
        let columns = |across| {
            let grid = Grid::new(Room {
                columns: 4,
                across,
                ..room(false, 8)
            })
            .unwrap();
            (grid.across, grid.cell_across, grid.cell(4).is_some())
        };
        assert_eq!(columns(99), (4, 24, true));
        assert_eq!(columns(43), (4, 10, true));
        assert_eq!(columns(34), (3, 10, true));
        assert_eq!(columns(5), (1, 5, true));
        // the rows of a horizontal bar likewise, keeping the reading order
        let grid = Grid::new(Room {
            rows: 4,
            across: 21,
            ..room(true, 4)
        })
        .unwrap();
        assert_eq!(places(&grid, 4), [(0, 0), (0, 21), (11, 0), (11, 21)]);
    }

    #[test]
    fn many_workspaces_shrink_and_then_page() {
        let at = |current| {
            Grid::new(Room {
                current,
                along: 400,
                ..room(false, 64)
            })
            .unwrap()
        };
        // 36 cells of 10 px fit
        assert_eq!(at(0).cell_along, 10);
        assert_eq!(at(0).size().1, 36 * 11 - 1);
        assert_eq!(places(&at(0), 64).len(), 36);
        assert!(at(35).cell(35).is_some() && at(35).cell(36).is_none());
        assert!(at(36).cell(35).is_none());
        assert_eq!(at(36).cell(36), Some((0, 0)));
        // the last page is short, and the module as long as ever
        assert_eq!(places(&at(63), 64).len(), 28);
        assert_eq!(at(63).size(), at(0).size());
        // before that, they only shrink
        let grid = Grid::new(Room {
            along: 400,
            ..room(false, 25)
        })
        .unwrap();
        assert_eq!((grid.cell_along, places(&grid, 25).len()), (15, 25));
    }

    #[test]
    fn labels_are_bounded_and_clean() {
        let workspaces = named(&["web\n\u{202e}x", " \u{7}", &"é".repeat(100)]);
        let cells = cells(&workspaces, &[], Label::Name);
        assert_eq!(cells[0].label, "web x");
        assert_eq!(cells[1].label, "2");
        assert_eq!(cells[2].label.chars().count(), MAX_LABEL);
        assert!(cells[2].label.ends_with('…'));
        assert!(cells[0].current && !cells[1].current);
        assert_eq!(super::cells(&workspaces, &[], Label::Number)[2].label, "3");
        assert_eq!(super::cells(&workspaces, &[], Label::None)[0].label, "");
    }

    #[test]
    fn only_placed_windows_mark_a_workspace() {
        let workspaces = named(&["1", "2", "3"]);
        let ids: Vec<u64> = workspaces.list().iter().map(|w| w.id).collect();
        let task = |place| Task {
            window: 1,
            icon: "x".into(),
            place,
            used: 0,
            state: crate::windows::TaskState::Minimized,
        };
        let tasks = [
            task(Place::Sticky),
            task(Place::Unlisted),
            task(Place::Pending),
            task(Place::On(ids[1])),
            task(Place::On(999)),
        ];
        let occupied: Vec<bool> = cells(&workspaces, &tasks, Label::Number)
            .iter()
            .map(|c| c.occupied)
            .collect();
        assert_eq!(occupied, [false, true, false]);
    }

    #[test]
    fn notches_count_from_what_was_asked_for() {
        let list = [1, 2, 3, 4, 5];
        let mut asked = Asked::default();
        assert_eq!(asked.step(&list, 1), None, "nothing is current");
        asked.told(Some(1), &list);
        assert_eq!(asked.step(&list, 1), Some(2));
        assert_eq!(asked.step(&list, 2), Some(4));
        // the answer to the first request does not take back the second
        asked.told(Some(2), &list);
        assert_eq!(asked.step(&list, 1), Some(5));
        assert_eq!(asked.step(&list, 1), None, "no wrapping");
        asked.told(Some(4), &list);
        asked.told(Some(5), &list);
        assert_eq!(asked.step(&list, -9), Some(1));
        // there and back before any answer
        let mut asked = Asked::default();
        asked.told(Some(2), &list);
        assert_eq!(asked.step(&list, 1), Some(3));
        assert_eq!(asked.step(&list, -1), Some(2));
        asked.told(Some(3), &list);
        assert_eq!(asked.step(&list, 1), Some(3));
    }

    #[test]
    fn a_switch_by_other_means_drops_what_was_asked() {
        let list = [1, 2, 3, 4];
        let mut asked = Asked::default();
        asked.told(Some(1), &list);
        asked.ask(2);
        asked.told(Some(4), &list);
        assert_eq!(asked.step(&list, -1), Some(3));
        // a new name leaves the request alone
        asked.told(Some(4), &list);
        assert_eq!(asked.step(&list, -1), Some(2));
        // a workspace that is gone is not counted from
        asked.told(Some(4), &[1, 3, 4]);
        assert_eq!(asked.step(&[1, 3, 4], -1), Some(1));
        asked.forget();
        assert_eq!(asked.step(&[1, 3, 4], -1), Some(3));
        for _ in 0..1000 {
            asked.ask(1);
        }
        assert_eq!(asked.pending.len(), MAX_ASKED);
    }
}
