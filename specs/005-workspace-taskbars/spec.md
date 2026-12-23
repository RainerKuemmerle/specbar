# Feature Specification: One taskbar per workspace

**Feature Branch**: `005-workspace-taskbars` (work happens on `main`)

**Created**: 2026-12-23

**Status**: Implemented

**Input**: Roadmap milestone M4: tint2's `taskbar_mode = multi_desktop`. One box per workspace, the
current one highlighted, each holding its windows. Also: match application ids by the program an
application runs.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See which window is on which workspace (Priority: P1)

Each bar shows one box per workspace, in the compositor's order, between the other items.

**Independent Test**: headless labwc with 4 workspaces and windows on several; screenshot and
compare with tint2.

**Acceptance Scenarios**:

1. **Given** 4 workspaces, **Then** 4 boxes of equal height 2 px apart, empty ones too, with the
   current workspace's box on its own background.
2. **Given** windows on different workspaces, **Then** each icon is in its workspace's box, also
   when several windows have the same application and title.
3. **Given** a window moves, or the user switches workspace, **Then** all bars follow at once.
4. **Given** a window shown on all workspaces, **Then** it is in every box; **when** that is
   switched off, only in the current one.
5. **Given** a workspace is added, removed or renamed, **Then** the boxes and windows follow.
6. **Given** a window opens, **Then** its icon appears once, in the right box.

### User Story 2 - Switch and act with the mouse (Priority: P1)

**Acceptance Scenarios**:

1. **Left** on the free space of a box: switches to that workspace. Other buttons and the wheel
   there: nothing.
2. An action on a task in a box of another workspace switches to that box's workspace first, as
   tint2 does. That holds for windows shown on all workspaces too, and for the wheel. **Middle**
   (close) is the exception: it closes without switching.
3. Left on a task of another workspace never minimizes it: it is shown and focused.
4. In the current box, mouse actions are those of the flat list.

### User Story 3 - Never lose a window (Priority: P1)

Which window is where comes from a compositor-specific side channel. When it is missing, broken or
disagrees, all windows stay visible.

**Acceptance Scenarios**:

1. **Given** no side channel (another compositor), **Then** the flat list of the previous feature,
   and no attempts to reach one.
2. **Given** the channel breaks, sends rubbish or stops answering, **Then** the flat list, and the
   boxes return once it works again; the bar never exits.
3. **Given** the channel does not know any of the bar's windows, **Then** the flat list rather than
   empty boxes.
4. **Given** a compositor that does not list workspaces, **Then** the flat list.
5. **Given** a window the channel does not (yet) place, **Then** it is shown in the current
   workspace's box once an answer should have covered it; until that answer it is held back.

### User Story 4 - Recognize more applications (Priority: P3)

1. **Given** a window whose application id matches neither a file name nor `StartupWMClass` but the
   name of the program an application starts (VS Code: `code`), **Then** it gets that
   application's icon. All other matches come first.

### Edge Cases

- Workspaces with the same name; more windows in a box than fit (M3's shrinking and `+N` pages
  work per box); very many workspaces.
- A window closing, or its identifier being used again by a new one, while an answer is under way.
- Minimized windows stay in their workspace's box.
- Huge, truncated or malformed messages.

## Requirements *(mandatory)*

- **FR-001**: With workspaces and placement available, the taskbar item MUST show one box per
  workspace, equal shares of its height, spaced like the panel's items, in workspace order, on
  every bar.
- **FR-002**: The current workspace's box MUST use its own background (tint2 background 2), others
  the taskbar background (1). Both MUST be configurable. The flat list uses the taskbar
  background.
- **FR-003**: Windows MUST be matched to their placement exactly, by identity, never by title or
  application id.
- **FR-004**: Windows shown on all workspaces MUST appear in every box.
- **FR-005**: Mouse behaviour MUST be as in User Story 2.
- **FR-006**: The placement channel MUST be optional, bounded, validated, and reconnected with
  bounded backoff. Without its address in the environment there MUST be no attempt.
- **FR-007**: Placement MUST NOT make the bar poll or wake while nothing changes, or block it.
- **FR-008**: Each box keeps its own page of too many tasks, the one with the window of that box
  that was active last.
- **FR-009**: Application ids MUST also match the program name of an entry's command, after all
  other rules, ignoring general interpreters and wrappers.

## Success Criteria *(mandatory)*

- **SC-001**: At scale 1 with 4 workspaces the boxes coincide with tint2's in position and size.
- **SC-002**: After a move or switch the bar shows the new state within one screen refresh or two.
- **SC-003**: No message on the side channel makes the bar exit or lose a window.
- **SC-004**: An idle bar wakes no more often than before.

## Assumptions

- The side channel is the IPC of the maintainer's labwc fork; its address is `LABWC_IPC_SOCK`.
- labwc gives no window to more than one workspace except those shown on all of them.
- Workspaces with the same name are told apart by their order, which labwc reports the same way
  through both channels.
- tint2's behaviour for clicks in other boxes was observed with tint2 17.0.1 in the rig.
- Right and middle clicks on free space are forwarded to the window manager by tint2; Wayland
  cannot do that.
- The first answer is awaited with empty boxes, for at most 5 s.
