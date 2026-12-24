# Feature Specification: Workspace indicator

**Feature**: `017-workspace-indicator` | **Created**: 2026-12-24 | **Status**: Ready
**Input**: Roadmap M9.5: a module that shows all workspaces and which one is current, without
their windows. Independent of the taskbar's boxes.

## User Scenarios & Testing

### User Story 1 - See and switch workspaces (Priority: P1)

A user adds `"workspaces"` to `panel.items` and gets one cell per workspace, the current one
highlighted. A left click switches, the wheel goes to the previous or next one, a tooltip names it.

**Independent Test**: four workspaces; click, scroll, switch by keyboard, `labwc --reconfigure`
with another list.

**Acceptance Scenarios**:

1. **Given** four workspaces, **Then** four cells in order, the current one with its own background.
2. **When** a cell is clicked, **Then** that workspace is current.
3. **When** the wheel turns several notches faster than the compositor answers, **Then** the
   workspace moves by that many, stopping at the first or last.
4. **When** workspaces are added, removed or renamed, **Then** the cells follow.
5. **Given** no labwc IPC, **Then** all of the above works.
6. **Given** no `"workspaces"` in `panel.items`, **Then** the bar is as before.

### User Story 2 - A grid and labels (Priority: P2)

`rows` or `columns` arranges the cells, such as 2 x 2 for four; a label shows the number, the
name or nothing.

### User Story 3 - Which workspaces have windows (Priority: P3)

With `mark_occupied` and the labwc IPC, cells of workspaces with windows carry a mark.

### Edge Cases

- More cells across than the bar is thick: cells shrink, then fewer stand across.
- More workspaces than the bar is long: cells shrink, then only the lines around the current one
  are shown.
- Names that are empty, very long, or contain control or direction characters.
- No workspace protocol, or no workspaces: the module takes no room.
- Both `rows` and `columns`: a configuration error naming the keys.

## Requirements

- **FR-001**: Panel item `workspaces`, not in the default items. Table `[workspaces]`.
- **FR-002**: One cell per workspace that is not hidden, in the compositor's order, numbered from 1.
  All bars show the same.
- **FR-003**: `rows` or `columns` (1 to 64; 0, the default, for none) is the number of rows or columns; cells are filled left
  to right, then top to bottom, with as many of the other as needed. Fewer workspaces use fewer.
  Without either, one row in a horizontal bar, one column in a vertical one.
- **FR-004**: `cell_size` `[width, height]`, default `[24, 20]`. Across the bar cells shrink to
  share the room; below 10 px fewer stand across. With a label, cells are not made lower than its text. Along the bar they shrink, to 10 px, when the
  module does not fit beside the other items; then only as many lines as fit are shown, the page
  with the current workspace. The module takes at most half of the bar's length.
- **FR-005**: `label` is `"number"` (default), `"name"` or `"none"`. A name is one line of at most
  32 characters without control characters; an empty one shows the number. Cells with names
  widen to the widest, up to 120 px, as far as the bar allows. A label wider than its cell shows its start
  and is cut off. A cell lower than the text shows no label.
- **FR-006**: Left click switches. Wheel up is the previous workspace, down the next, one per
  notch, with no wrapping at the ends, anywhere on the module. Notches count from the workspace
  last asked for, not the one last reported.
- **FR-007**: The tooltip is the workspace's name, or "Workspace N" for an empty one. `tooltip =
  false` turns it off.
- **FR-008**: `mark_occupied` (default false) draws a mark in `mark_color` on each workspace with
  a window, minimized ones too. Windows on all workspaces do not count, nor do windows the IPC has
  not placed. Without the IPC there is no mark and nothing else changes. Without a
  taskbar, the message about a lost IPC speaks of the marks.
- **FR-009**: Backgrounds: `background` for the module, `cell_background` (a new built-in `cell`,
  visible without a label and under the pointer) and `current_background`, each with normal,
  hover and pressed paint.
- **FR-010**: Where one column (or row) of cells stands across the bar, a cell is clickable over
  the whole thickness.
- **FR-011**: Without the item, the bar is pixel-identical to before and wakes no more often.

## Success Criteria

- **SC-001**: Usable on all four edges at scales 1 and 1.5 and on two outputs.
- **SC-002**: 0 differing pixels without the item, at scales 1 and 1.5.
- **SC-003**: N notches sent without pause move min(N, distance to the end) workspaces.

## Assumptions

- No wrapping: a fast scroll ends at the first or last workspace, which is predictable.
- `rows` with `columns` is an error rather than a fixed grid: a grid smaller than the number of
  workspaces would have to hide some.
- Sticky windows are on every workspace, so a mark for them would say nothing.
- No colour of its own for the current cell's text; M11's themes can add one.
- Labels in `color`; the default font is `monospace 9`.
