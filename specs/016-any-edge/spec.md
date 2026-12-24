# Feature Specification: Any edge

**Feature**: `016-any-edge` | **Created**: 2026-12-24 | **Status**: Ready
**Input**: Roadmap M9: the bar on any screen edge, horizontal too.

## User Scenarios & Testing

### User Story 1 - The bar on another edge (Priority: P1)

A user sets `position` to `right`, `top` or `bottom` and `size` to a thickness, and gets the same
bar there: every module shows, reserves its space and reacts to the mouse as on the left.

**Independent Test**: start on each edge; screenshot, maximize a window, click each module.

**Acceptance Scenarios**:

1. **Given** `position = "top"`, **When** specbar starts, **Then** a horizontal bar spans the top,
   items run left to right in the configured order, and a maximized window starts below it.
2. **Given** `position = "right"`, **Then** the bar looks as on the left, at the right edge.
3. **Given** no `position` and no `size`, **Then** the bar is as before.

### User Story 2 - Popups open away from the bar (Priority: P1)

Tooltips, tray menus with submenus and the calendar open beside their item, on the side away from
the edge, and stay on the screen.

**Acceptance Scenarios**:

1. **Given** a bottom bar, **When** the clock is clicked, **Then** the calendar is above the bar.
2. **Given** a right bar, **When** a submenu opens, **Then** it is left of its menu.
3. **Given** a short or narrow output or a fractional scale, **Then** popups stay on screen.

### User Story 3 - The clock in a horizontal bar (Priority: P2)

A horizontal bar shows date and time in one line, or two if configured. Vertical bars keep
`clock.lines`.

### User Story 4 - An existing configuration (Priority: P1)

A configuration written before this feature loads and looks the same, with or without `width`.

### Edge Cases

- More windows than fit along a horizontal bar: shrink, then pages with `+N`, readable.
- A thickness smaller than the icons or text: icons shrink, text is clipped, nothing fails.
- Items longer than the bar: the taskbar gets nothing; the rest is cut off at the far end.
- Changing volume or battery level does not make neighbours jump within the usual range.
- `width` and `size` both set, or an unknown `position`: a configuration error naming the key.

## Requirements

- **FR-001**: `panel.position` is `"left"` (default), `"right"`, `"top"` or `"bottom"`.
- **FR-002**: `panel.size` (1 to 1000, default 42) is the thickness on any edge. `width` is
  accepted as its old name; setting both is an error.
- **FR-003**: The bar is anchored to its edge, spans it, and reserves `size`.
- **FR-004**: Launcher, button boxes, taskbar (flat and per workspace), tray, battery, volume and
  clock lay out along the bar; boxes span the bar across. Icons in the launcher and tray form as
  many rows (horizontal) or columns (vertical) as fit across.
- **FR-005**: Click areas reach across the whole bar wherever a single row or column does, so the
  screen edge can be hit.
- **FR-006**: In a horizontal bar, tasks are `task_size` long, shrink to `task_min_size` and then
  page; `task_padding` is measured across the bar (from the top), as it is from the left in a
  vertical one.
- **FR-007**: In a horizontal bar the volume's number stands beside its icon.
- **FR-008**: `clock.horizontal_lines` (1 to 4 lines, as `clock.lines`) is what horizontal bars
  show; default one line with date and time.
- **FR-009**: Popups open on the side away from the edge; submenus to the right, or to the left on a right bar or where the
  screen leaves no room; a bottom bar's submenus stay above it; all stay on screen.
- **FR-010**: With `position = "left"` the bar, its tooltips, menus and calendar are unchanged
  pixel for pixel.
- **FR-011**: Edge and thickness belong to each bar, so that a later per-monitor setting or a
  reload can differ without new global state.

## Success Criteria

- **SC-001**: All modules are visible and clickable on all four edges at scales 1 and 1.5.
- **SC-002**: 0 differing pixels on the left edge in the rig's comparison, at scales 1 and 1.5.
- **SC-003**: No popup leaves the screen on any edge, also at 640x480.

## Assumptions

- `width` stays as a silent alias: a warning would add noise for a setting that still means the same.
- Padding values stay `[x, y]` of the screen on every edge; all built-in ones are square.
- A right bar is the left bar moved, not mirrored: icons keep their offset from the left.
- Icon and font sizes following the thickness (optional in the roadmap) are left out: see research.md.
- Not here: reload, per-monitor settings, restart, packaging (M10).
