# Feature Specification: Three months and a whole year in the calendar

**Feature**: `039-calendar-views` | **Created**: 2026-12-26 | **Status**: Implemented
**Input**: Roadmap M26. Extends `014-calendar`.

## User Scenarios & Testing

### US1 — More than one month at a click (P1)

1. **Given** the defaults, **when** the clock is middle clicked, **then** the previous, current and
   next month open side by side; a right click opens January to December with the year as the title.
2. Arrows, wheel and Left/Right/Page keys move by one month, or in the year by one year; Up and
   Down move by a year in all views; Home and the title go back to today.
3. Week numbers, weekend colour, first weekday, grid, today's mark, hover and click to copy are as
   with one month. Days of neighbouring months are empty cells. Further clocks appear once, below.
4. Midnight moves today's mark; a view that shows today's months goes on doing so.

### US2 — Change views (P1)

With a calendar open, the clock's button of another view replaces it; the button of the same view
closes it. A button with a command or with nothing only closes, as every press on the bar does.

### US3 — It fits (P1)

The popup is never larger than what the bar leaves of its output (see research.md for the order).

### US4 — Keep my configuration (P2)

`command`, `middle_command` and `right_command` take `"calendar"`, `"calendar:3"`,
`"calendar:12"`, `""` or a command. A command of one's own on the left click leaves the other two
at their defaults.

### Edge Cases

- Another number after `calendar:` is a configuration error naming the key.
- At the ends of the years 1 and 9999 three months are the first or last three.
- Nothing fits: of a year three months are shown, and of three one, as configured.
- A week row without a day of its month has no week number.

## Requirements

- **FR-001**: The left click's calendar is unchanged to the pixel.
- **FR-002**: No timer or wakeup more while no calendar is open.

## Success Criteria

- **SC-001**: The year is whole at 1280x720, 1024x600 and scales 1, 1.5 and 2, on every edge.
- **SC-002**: Opening the year takes a fraction of a second; time and memory are recorded.

## Assumptions

- The month captions have no year; the title does (`2026 – 2027` where three months span two).
- No new words of the bar's own.
