# Feature Specification: Bar with a Clock

**Feature Branch**: `002-bar-with-clock` (work happens on `main`)

**Created**: 2026-12-23

**Status**: Implemented

**Input**: Roadmap milestone M1: an empty bar with a clock. It proves the surface, the styling model
that later modules build on, text rendering and pointer input. The reference look is that
of a tint2 bar.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See the bar and the time (Priority: P1)

The user starts specbar without any configuration. A 42 px bar appears on the left edge of every
monitor, with a clock at its bottom end that looks like the one tint2 draws. Windows do not cover it.

**Why this priority**: this is the smallest bar that is useful every day.

**Independent Test**: start it in a headless compositor and take a screenshot.

**Acceptance Scenarios**:

1. **Given** no configuration file, **When** specbar starts, **Then** each output shows a bar 42 px
   wide over its full height, with the date above the time in a box at the bottom, and the rest of
   the bar transparent.
2. **Given** the bar is shown, **When** a window is maximized, **Then** the window starts to the
   right of the bar.
3. **Given** the bar is shown, **When** the minute changes, **Then** the clock shows the new time.
4. **Given** the bar is shown, **When** a monitor is added, removed, or all are removed and one
   returns, **Then** every present monitor has exactly one bar and specbar keeps running.
5. **Given** an output scale of 1, 1.25, 1.5 or 2, **Then** borders are solid lines and text is as
   sharp as the output allows.
6. **Given** the clock is shown, **When** the system time zone changes, the clock is set, or the
   machine resumes from suspend, **Then** it shows the correct local time without delay.

### User Story 2 - Click the clock (Priority: P2)

The clock reacts to the pointer and starts the calendar.

**Independent Test**: move and click a virtual pointer; compare screenshots; observe the command.

**Acceptance Scenarios**:

1. **Given** the pointer is over the clock, **Then** the arrow cursor is shown and the clock uses
   its hover background.
2. **Given** the left button is held over the clock, **Then** it uses its pressed background.
3. **Given** the left button is released over the clock it was pressed on, **Then** the configured
   command (by default a calendar program) runs once, independent of the bar.
4. **Given** the button is released elsewhere, **Then** nothing runs.

### User Story 3 - Configure the look (Priority: P2)

The user writes a configuration file to change sizes, colours, fonts, the clock and the order of
panel items. Mistakes are reported clearly.

**Independent Test**: start with good and bad files.

**Acceptance Scenarios**:

1. **Given** a file that redefines a background, **When** specbar starts, **Then** the bar uses it,
   including separate normal, hover and pressed colours and opacities for fill and border.
2. **Given** a file with an unknown key or a bad value, **When** specbar starts, **Then** it prints
   the file, the line and the key, and exits with a non-zero status without showing a bar.
3. **Given** `--config PATH`, **Then** that file is used instead of the default location.

### Edge Cases

- No font of the configured family: another font is used and a warning is printed.
- The compositor closes a bar's surface: it is recreated, a bounded number of times.
- The compositor lacks the layer-shell protocol: diagnostic and non-zero status.
- The click command does not exist or fails: the bar keeps running.
- The bar is too narrow or low for the clock: content is clipped, nothing fails.
- Command line errors: unknown argument, `--config` without a path, unreadable explicit file.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: specbar MUST show one bar on each output, at the left edge, full height, on the `top`
  layer, and reserve its width.
- **FR-002**: The panel background MUST be transparent by default.
- **FR-003**: Configuration MUST be a TOML file at `$XDG_CONFIG_HOME/specbar/config.toml`
  (`~/.config` if unset), or the one given with `-c`/`--config`. Without a file at the default
  location, built-in defaults apply.
- **FR-004**: Unknown keys and bad values MUST stop specbar with a message naming file, line and key.
- **FR-005**: The configuration MUST offer named backgrounds (fill and border colour, each with an
  opacity, and a border width; separately for normal, hover and pressed), per-module background,
  padding and spacing, fonts, and an ordered list of panel items.
- **FR-006**: The clock MUST show configurable lines, by default `%d %b` at 8 pt over `%H:%M` at
  10 pt in UbuntuMono Nerd Font Mono, centred. Points are converted at 96 dpi.
- **FR-007**: The clock MUST change at minute boundaries (every second if a configured format
  shows seconds), and MUST be correct after suspend, after
  the clock is set, and after a time zone change.
- **FR-008**: Panel modules MUST share one mechanism for hover, pressed and click: a click is a
  press and release of the same button on the same item.
- **FR-009**: A left click on the clock MUST start the configured command, detached, leaving no
  zombie process.
- **FR-010**: The bar MUST redraw only when its visible content changes, and MUST NOT wake up
  periodically more often than the clock changes.
- **FR-011**: Rendering MUST follow integer and fractional output scales.

### Key Entities

- **Background**: named style with fill, border and border width for three pointer states.
- **Panel item**: entry of the ordered item list; either of fixed length or filling the rest.

## Success Criteria *(mandatory)*

- **SC-001**: With defaults, the clock box matches tint2's in size, colours and text position
  within 2 px.
- **SC-002**: The clock changes within 1 second of the minute.
- **SC-003**: With the bar shown and the pointer idle, specbar wakes only for the minute tick and the
  compositor's answer to the redraw.
- **SC-004**: Each invalid configuration tested is reported with its key and a non-zero status.

## Assumptions

- Only the `clock` and `taskbar` items exist. `taskbar` is empty space that takes the rest of the
  bar, so that the clock sits at the bottom; M3 fills it.
- specbar's `padding` is `[x, y]` in screen directions for panel and modules. tint2 instead reads
  the panel's padding along the panel (see research.md); both are zero in the reference setup.
- A background table in the file replaces the built-in one of that name completely. `hover`
  defaults to the normal values and `pressed` to the hover values.
- Commands are run by `sh -c`, as tint2 does. Only the left click command exists in M1.
- The configuration is read at startup only.
- `TZ`, if set, decides the time zone, as for other programs.
- The pointer cursor is the normal arrow, as with tint2.
- One seat is assumed for hover and pressed state.
