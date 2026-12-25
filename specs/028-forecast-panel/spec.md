# Feature Specification: Forecast panel

**Feature Directory**: `specs/028-forecast-panel` | **Created**: 2026-12-25 | **Status**: Draft
**Input**: Roadmap M16, "Forecast panel": a click on the weather opens a small panel in the style of
the calendar.

## User Scenarios & Testing

1. **P1 Forecast on a click.** A click on the weather opens a panel beside the bar: the weather of
   now, the next hours, and the coming days with symbol, lowest and highest temperature and chance of
   rain. It closes by a second click, a click elsewhere or Escape. *Test*: with a recorded answer,
   click and look.
2. **P1 Any script.** Another script can hand over a panel of its own the same way, without the bar
   knowing what it is about. *Test*: a script printing rows of text shows them.
3. **P1 Nothing changes unasked.** A script without panel content, and a script item with a left
   click command of its own, behave as before. *Test*: existing configurations.
4. **P2 Stays true while open.** New output of the script updates the open panel; old data is marked
   as old. *Test*: change the output, move the clock.

### Edge Cases

Panel content that is malformed, of the wrong type, huge, deeply filled or full of control
characters; content that disappears while the panel is open; the item disappearing; the script
failing; a weather record kept by the earlier version of the script; a panel too wide or too long;
a reload while open; all four edges.

## Requirements

- **FR-001** A script's JSON output may carry an optional field `panel`: a title, rows of cells and a
  footer. A cell has text, a glyph, a colour class, an alignment and may be large. Rows can be parted
  into blocks whose columns are aligned separately. The bar knows nothing of what it is about.
- **FR-002** All of it is bounded (rows, cells, lengths, the size of the line as before) and cleaned
  as other script text is. Invalid content is left out; the item itself (text, glyph, tooltip,
  colour, commands) is never affected by it.
- **FR-003** Without `panel` the output means what it meant before.
- **FR-004** A left click on a script item with panel content opens the panel, unless the script's
  table sets `command`, which then runs as before.
- **FR-005** The panel behaves as the calendar and the volume panel do: it takes the keyboard,
  closes by Escape, a click elsewhere or a second click, is right on all four edges and at
  fractional scales, and only one popup is open at a time. A configuration reload closes it, as
  the other popups.
- **FR-006** While open it follows the script's output. It closes if the content, the item or the bar
  goes.
- **FR-007** Its colours come from the theme: the text and background of menus, and for a class the
  script's `states`.
- **FR-008** The weather example fills the panel: now, up to five following hours, and the coming
  days with symbol, lowest and highest temperature and chance of rain; old data is marked with its
  age; the source and licence (Open-Meteo.com, CC BY 4.0) are named.
- **FR-009** No additional requests and nothing further sent about the user: still at most one
  request in 15 minutes. The same request may ask for more hourly values. A record kept by the
  earlier script is still shown, without what it lacks.
- **FR-010** The bar never goes online. A closed panel costs no wakeups.
- **FR-011** README and `docs/` describe the field, the click and the weather panel, with a
  screenshot of made-up data.

## Success Criteria

- **SC-001** One click shows today and the coming days; one more, or Escape, removes it.
- **SC-002** No output of a script, however hostile, ends the bar or changes what its item shows.
- **SC-003** Existing configurations with a `command` behave as before.
- **SC-004** An hour of runs sends at most four requests, as before.

## Assumptions

- The bar adds no words of its own to the panel: every text is the script's (M18 translates them in
  the script).
- The panel is read only: nothing in it can be clicked.
- A user who copied the earlier example documentation has `command = "xdg-open …"` for the weather and
  removes that line to get the panel.
- Coming days are those the answer already has: four after today.
