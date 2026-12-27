# Feature Specification: Rounded corners

**Feature**: `042-rounded-corners` | **Created**: 2026-12-27 | **Status**: Implemented
**Input**: Roadmap M29.

## User Scenarios & Testing

### US1 — Round corners (P1)

1. **Given** `radius = 8` in a `[background.NAME]`, **when** the background is used anywhere (boxes,
   launcher, task and workspace cells, tooltips, menus, calendar, panels, on-screen display, the bar
   itself), **then** its border and fill follow the same curve, smooth at every scale.
2. **Given** a see-through border and fill, **then** no seam shows where they meet.
3. **Given** a radius larger than half the shorter side, **then** the ends are round.
4. **Given** a popup or a bar with a rounded background, **then** the desktop shows in the corners.

### US2 — Contents stay inside (P1)

What lies in a box (a highlighted row, a day of the calendar, a cell, a caption, another box) does
not show outside the box's corners. The sign for a mistake in the configuration moves in from the
bar's corner and stays whole.

### US3 — Nothing changes without it (P1)

With `radius` 0, the default, every picture is the same to the pixel and drawn as fast as before.

### Edge Cases

- A radius outside 0 to 100 is a mistake like any other; the background is read with 0.
- A border wider than the radius: round outside, square inside.
- A box with nothing to see (fill and border transparent) cuts nothing.
- A reload changes the radius of a running bar, and back.

## Requirements

- **FR-001**: `radius`, an integer from 0 to 100 in logical pixels, 0 by default, holds in every
  pointer state.
- **FR-002**: All four sides have the border, so all four corners have the radius. There is no
  choice of corners (tint2 has `border_sides` and per-corner rounding; specbar has neither).
- **FR-003**: A popup whose background is rounded keeps its content clear of the curve: its padding
  is raised where the radius needs it. The bar's items keep their sizes and padding.
- **FR-004**: No new dependency.

## Out of scope

Rounding of level bars, separators and other plain marks; backgrounds in theme files (a theme has
colours only); the window of M30.
