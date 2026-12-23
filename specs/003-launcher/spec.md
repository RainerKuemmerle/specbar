# Feature Specification: Launcher

**Feature Branch**: `003-launcher` (work happens on `main`)

**Created**: 2026-12-23

**Status**: Implemented

**Input**: Roadmap milestone M2: a launcher panel item that starts the applications named by
`.desktop` files, looking like tint2's launcher.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See the launcher (Priority: P1)

The user starts specbar. At the top of each bar a box shows the icons of the configured
applications, one below the other, as tint2 draws them.

**Independent Test**: screenshot in a headless compositor, compared with tint2.

**Acceptance Scenarios**:

1. **Given** the default configuration and the three applications installed, **Then** a 42 x 86 px
   box at the top holds three 24 px icons at the positions tint2 uses.
2. **Given** a configured file that is missing or unusable, **Then** a warning names it, the other
   icons are shown and the bar runs.
3. **Given** an application whose icon cannot be found or read, **Then** a generic icon is shown.
4. **Given** an output scale of 1.25 or 2, **Then** icons are rendered at the device pixel size.

### User Story 2 - Start an application (Priority: P1)

A left click on an icon starts the application, which gets the focus.

**Independent Test**: click stub applications that record how they were started.

**Acceptance Scenarios**:

1. **Given** an entry, **When** its icon is clicked, **Then** its command runs with arguments split
   as the Desktop Entry specification says, without a shell, in its `Path` if set.
2. **Given** the application has been started, **Then** it is independent of the bar, survives the
   bar's exit, and leaves no zombie when it ends.
3. **Given** a compositor with activation support, **Then** the application receives an activation
   token and its window gets the focus.
4. **Given** a compositor without it, or one that never answers, **Then** the application still
   starts.

### User Story 3 - Pointer feedback (Priority: P2)

**Acceptance Scenarios**:

1. **Given** the pointer is over an icon's row, **Then** the icon shows its hover background and is
   10 % brighter.
2. **Given** the left button is held there, **Then** the pressed background and 25 % brighter.
3. **Given** the button is released elsewhere, **Then** nothing starts.

### User Story 4 - Configure the launcher (Priority: P3)

The user lists other applications, another icon theme, icon size, padding, backgrounds and colour
adjustments, and places the launcher anywhere among the panel items.

### Edge Cases

- No usable entry: the launcher takes no space.
- Wider bar or smaller icons: several columns, filled row by row as tint2 does.
- Oversized, truncated, hostile or cyclic files (entries, theme indexes, images): skipped with the
  generic icon or a warning, never a crash or unbounded memory use.
- The command of an entry does not exist: a diagnostic on click, the bar runs on.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The panel MUST offer a `launcher` item; the default items are launcher, taskbar, clock.
- **FR-002**: The launcher MUST read the configured `.desktop` files in order, expanding a leading
  `~`. The default list is that of the reference tint2 setup.
- **FR-003**: From each file it MUST use `Name` (localized), `Exec`, `Icon`, `Path`, `Terminal`,
  `TryExec`, `Hidden` and `NoDisplay`. An entry that is `Hidden`, has no usable `Exec`, or whose
  `TryExec` is not found MUST be skipped with a warning. `NoDisplay` entries are shown, as the user
  listed them.
- **FR-004**: Icons MUST be found by the Icon Theme specification in the configured theme (default
  `Adwaita`), its parents, `hicolor` and the pixmap directories, or by absolute path, as PNG or SVG.
- **FR-005**: Image and entry files MUST be treated as untrusted and bounded in size.
- **FR-006**: Icons MUST be rendered at the device pixel size of each output.
- **FR-007**: A colour adjustment (alpha, saturation, brightness) MUST match tint2's `*_asb`;
  defaults: launcher icon `100 0 0`, hover `100 0 10`, pressed `100 0 25`.
- **FR-008**: A click MUST start the application detached; `Exec` field codes MUST be handled with no
  file or URL given.
- **FR-009**: With `Terminal=true` the command MUST run in the configured terminal
  (default `x-terminal-emulator -e`).
- **FR-010**: The bar MUST request an activation token for the click and pass it as
  `XDG_ACTIVATION_TOKEN` and `DESKTOP_STARTUP_ID`, waiting at most 1 s for it.
- **FR-011**: Geometry, backgrounds and hit areas MUST follow tint2: with one column, the whole
  width of the bar at an icon's height is its click area.

## Success Criteria *(mandatory)*

- **SC-001**: At scale 1 the launcher box and icons coincide with tint2's, pixel positions equal.
- **SC-002**: A click starts the application with no noticeable delay, and it receives the focus.
- **SC-003**: After any number of launches no zombie remains.
- **SC-004**: No file content makes the bar exit.
- **SC-005**: The memory the icons add is measured and recorded.

## Assumptions

- Entries are read at startup and icons when first drawn; changes need a restart of specbar.
- `launcher.icon_theme` applies to the whole panel, so it lives in `[panel]`, for M3 and M6.
- `Terminal=true`: none of the configured applications uses it; a config key is enough.
- A launcher with nothing to show takes neither space nor spacing.
- D-Bus activation (`DBusActivatable`) is not used; `Exec` is required.
- Tooltips come with M5.
