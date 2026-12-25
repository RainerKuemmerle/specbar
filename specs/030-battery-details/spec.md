# Feature Specification: Battery details

**Feature**: `030-battery-details` | **Created**: 2026-12-25 | **Status**: Draft
**Input**: Roadmap M17.5.

## User Scenarios & Testing

### US1 — The drawn battery by choice (P1)

With `icons = []` in `[battery]` the bar draws its own battery, filled to the exact level.

1. **Given** `icons = []`, **when** the battery discharges at 37 %, **then** the drawn battery is
   filled to 37 %, in the colour of its level (normal, warning, critical).
2. **Given** `icons = []` and no `charging_icon` or `plugged_icon` in the file, **when** the machine
   charges or is plugged in, **then** those states are drawn too.
3. **Given** a running bar, **when** the file changes between `icons = []` and glyphs, **then** the
   bar follows.

### US2 — Level and state together (P1)

The drawn battery keeps its fill while charging (a bolt on it) and while plugged in (a plug on it).

1. **Given** any level from 0 to 100 %, **when** it charges or is plugged, **then** level and sign
   can both be read at real size on bars 24 to 72 thick.
2. The sign has its own colour; the case and the fill keep the battery's.

### US3 — Several batteries (P2)

1. **Given** two or more laptop batteries, **then** the bar shows one battery: their average,
   weighted by capacity; by the plain mean if any capacity is unknown.
2. **Then** the tooltip has the total as before, followed by one line per battery,
   "Battery 1: 80%, discharging", in an order that does not depend on when they appeared.
3. **Given** one battery, **then** the tooltip is as before.

### Edge Cases

- A battery is removed while the bar runs: the tooltip is that of one again.
- Batteries of mice, keyboards and headsets are not listed and do not count.

## Requirements

- **FR-001**: `battery.icons = []` is accepted and selects the drawn battery.
- **FR-002**: The default glyphs stay; where no font has a glyph, the same drawing is used.
- **FR-003**: With `icons = []`, `charging_icon` and `plugged_icon` select the drawing unless the
  file sets them; a set one is used as it is.
- **FR-004**: The drawn battery shows the level in every state.
- **FR-005**: `battery.sign_color` (default: the theme's `text`) colours bolt and plug. A gap is
  left in the fill around them.
- **FR-006**: Font glyphs are unchanged: one glyph, one colour.
- **FR-007**: Per-battery tooltip lines as in US3, numbered in the order of UPower's object paths.
  Words: "charging", "discharging", "fully charged", "not charging" (on mains), "not in use" (on
  battery).
- **FR-008**: Warnings, commands and colours go by the total, as before.

## Success Criteria

- **SC-001**: At 100 % scale on a bar 24 thick, the three states can be told apart, and levels
  0, 25, 50, 75 and 100 % from one another, in pictures of the three checked themes.

## Assumptions

- 5 % and 0 % differ by less than a pixel on a thin bar; the colour and the tooltip tell.
- A battery in another state than charging, discharging or full is "not charging" on mains and
  "not in use" on battery; a full one is one that says so, or one at 100 % on mains.
- No translation here (M18); the words are in one place.
