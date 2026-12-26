# Feature Specification: On-screen display

**Feature**: `035-osd` | **Created**: 2026-12-26 | **Status**: Draft
**Input**: Roadmap M22.

## User Scenarios & Testing

### US1 — See what a key did (P1)

With `[osd] show` naming them, a popup with symbol, level bar and percentage appears when the
volume, a mute, the microphone's mute or the screen's brightness is changed by a key or another
program, and goes away by itself.

1. **Given** `show = ["volume"]` and no volume item, **when** something else changes the default
   output's volume or mute, **then** the display appears.
2. **Given** a display that is up, **when** there is another change, **then** the same one shows
   it and stays for the whole time again.
3. **Given** a muted output, a level above 100 % or 0 %, **then** each can be told at a glance.

### US2 — Only for news (P1)

1. Nothing appears at the start, on a reload, when the sound server or the backlight first
   reports or comes back, or when another device becomes the default.
2. Nothing appears for a change made on the bar (wheel, click, the panel's slider), also when
   the server or the hardware confirms a slightly different value.
3. Nothing appears for a report of the value that is known.

### US3 — Out of the way (P1)

1. It takes no keyboard and no pointer and reserves no space.
2. While it is not shown there is no surface, no timer and no wakeup.
3. Without `[osd]` specbar asks the sound server for no more than before.

### Edge Cases

- The compositor closes the surface, or its output is unplugged: the next change makes another.
- A named output that is not there: the compositor chooses.
- A mute from elsewhere while the bar's own change of the level is unanswered: shown.
- Over a lock screen: the compositor's business; it is not shown there.

## Requirements

- **FR-001**: `[osd]` with `show` (default `[]`), `position`, `margin`, `monitor`, `timeout`,
  `size`, `font`, `background`, `color`, `muted_color`, `bar_color`, `track_color`.
- **FR-002**: One surface for all monitors, on the overlay layer, with an empty input region.
- **FR-003**: The microphone is shown for its mute only.
- **FR-004**: Above 100 % the bar is full, the part above in the theme's `warning`.
- **FR-005**: `[[monitor]]` sections have no `[osd]`.

## Success Criteria

- **SC-001**: Readable at scales 1 and 1.5 in `default`, Frappé and Latte, in pictures.
- **SC-002**: With the display hidden, the bar wakes as often as without it.
