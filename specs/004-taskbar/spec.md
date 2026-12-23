# Feature Specification: Taskbar, one flat list

**Feature Branch**: `004-taskbar` (work happens on `main`)

**Created**: 2026-12-23

**Status**: Implemented

**Input**: Roadmap milestone M3: a panel item with one icon per window, like tint2's taskbar,
in one list. It is also the fallback of M4's per-workspace boxes.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See the open windows (Priority: P1)

Between launcher and clock, a box on every bar shows one icon per window, of all monitors.

**Independent Test**: open test windows in a headless compositor; screenshot and compare with tint2.

**Acceptance Scenarios**:

1. **Given** three windows, **Then** every bar shows three icons in cells of 34 px, 1 px apart,
   where tint2 draws them.
2. **Given** windows of the same application and of others, **Then** they are ordered by application
   and, within one, by age. A title change moves nothing.
3. **Given** a window is focused, **Then** its cell has the active background; a minimized window's
   icon is at 35 % opacity; others at 90 %.
4. **Given** a window opens, closes, or changes state, **Then** every bar follows at once.
5. **Given** a compositor without the window protocol, **Then** the box is empty and the bar runs.

### User Story 2 - Act on a window with the mouse (Priority: P1)

**Acceptance Scenarios**:

1. **Left** on a task: the window is minimized if it is the active one, else it is shown and focused.
2. **Middle**: closes it. **Right**: maximizes it, or restores it.
3. **Wheel up**: shows and focuses it. **Wheel down**: minimizes it. One action per wheel notch or
   per notch-length of touchpad travel; nothing happens if the window already is in that state.
4. **Given** the window closes or moves between press and release, **Then** no other window is
   acted on.
5. **Given** the pointer is over a task, **Then** it has the hover (pressed) background and its icon
   is brightened as in the launcher.

### User Story 3 - Recognize windows (Priority: P2)

**Acceptance Scenarios**:

1. **Given** a window of an installed application, **Then** it shows that application's icon, also
   if the window's application id differs from the file name in case, is the `StartupWMClass`, or
   only the last segment of a reverse-DNS name matches.
2. **Given** no such application but an icon of the id's name, **Then** that icon.
3. **Given** neither, **Then** a generic icon.
4. **Given** an application installed while the bar runs, **Then** its windows get its icon without a
   restart.

### User Story 4 - Many windows (Priority: P2)

**Acceptance Scenarios**:

1. **Given** more windows than fit at 34 px, **Then** all cells shrink evenly, as in tint2, and the
   icons shrink with them.
2. **Given** more than fit at the smallest cell (18 px), **Then** a page of them is shown, the one
   holding the window that was active last, and a last cell shows how many are not shown (`+N`).
3. **Given** a click on that cell, **Then** the first window of the next page (wrapping) is focused,
   so that the page follows.

### User Story 5 - Configure (Priority: P3)

The user changes sizes, backgrounds, icon adjustments and the action of each mouse button.

### Edge Cases

- Dialogs and other windows with a parent that is listed get no task of their own. The parent's task
  is active while such a child is focused, as in tint2.
- Windows without an application id or title; very long ones; hundreds of windows.
- A window that vanishes at any point, also while pressed; a compositor that ends the window list.
- Oversized, broken or looping application files and parent chains: never a crash.

## Requirements *(mandatory)*

- **FR-001**: The `taskbar` panel item MUST fill the space the other items leave, drawn with its
  background even when empty, one box per bar.
- **FR-002**: It MUST list the windows the compositor announces, through the window protocol of
  wlroots only, and work as an empty box without it or after the compositor ends the list.
- **FR-003**: It MUST keep at most 256 windows, and bound titles (1024 bytes) and ids (256 bytes).
- **FR-004**: Windows MUST be ordered by application id without regard to case, then by the order
  of their appearance.
- **FR-005**: Default look: box background 1; task background 5, active 3, minimized 5; icon
  adjustment normal `90 0 0`, active `100 0 0`, minimized `35 0 0`; hover and pressed as the panel's.
- **FR-006**: Geometry MUST follow tint2 for this setup: cells of 34 px, 1 px apart, icon 32 px at
  4 px inside the left border; the click area of a task is the whole width of the bar.
- **FR-007**: Each mouse input (left, middle, right, wheel up, wheel down) MUST be configurable with
  tint2's action names: `none`, `close`, `toggle` (show and focus), `iconify`, `toggle_iconify`,
  `maximize_restore`.
- **FR-008**: Minimizing SHOULD tell the compositor where the task is, for animations.
- **FR-009**: The bar MUST redraw only when the taskbar looks different; a title change MUST NOT
  redraw.
- **FR-010**: Application files MUST be read only when a window needs them, bounded in number and
  size, and not on title changes.

## Success Criteria *(mandatory)*

- **SC-001**: At scale 1, cells and icons coincide with tint2's in position and size.
- **SC-002**: Every mouse action has its effect on the window within one screen refresh.
- **SC-003**: No window behaviour or application file makes the bar exit.
- **SC-004**: An idle bar with windows open wakes no more often than without.

## Assumptions

- The box uses background 1 also though tint2 paints its only desktop as current (background 2):
  M4 adds the current-workspace highlight.
- `toggle` in tint2 only activates; `toggle_iconify` also minimizes the active window.
- tint2 hides transient windows only if they carry a window state, usually modal dialogs. Wayland
  does not say which are modal, so every child of a listed window is hidden.
- tint2 keeps 32 px icons and crops them when cells shrink; specbar scales them instead.
- Application ids are compared ignoring case, not with tint2's natural number order.
- Urgent windows, tooltips (M5) and workspaces (M4) are out of scope.
