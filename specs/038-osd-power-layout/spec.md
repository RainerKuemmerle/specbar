# Feature Specification: Mains power and keyboard layout on the on-screen display

**Feature**: `038-osd-power-layout` | **Created**: 2026-12-26 | **Status**: Implemented
**Input**: Roadmap M25. Extends `035-osd`.

## User Scenarios & Testing

### US1 — Plugging in needs no notification (P1)

With `"power"` in `[osd] show`, connecting or disconnecting mains power shows the drawn battery
(bolt, plug or no sign), the level bar and the percentage, with or without the battery item.

1. **Given** UPower telling mains, state and percentage one after the other, **then** one display
   appears with the settled values, at once to the eye.
2. **Given** a display that is up, **when** charging starts later, **then** it shows the bolt and
   goes at the time it would have.

### US2 — See the layout a key selected (P1)

With `"keyboard-layout"`, a switch by keys or another program shows `DE  German`, with or without
the item; `[keyboard_layout] names` applies.

### US3 — Only for news (P1)

Nothing appears at start-up, on reload, after UPower or the IPC come back, when a battery or a
keyboard comes or goes, for a layout chosen on the bar, or when labwc's set of layouts changes.
After a suspend only if the mains differ.

### Edge Cases

- No laptop battery: nothing, there is nothing to draw.
- Unplugged and plugged again within the quarter second: nothing.
- Several keyboards: one display per switch.
- A long, right-to-left or unprintable name: cleaned, bounded, cut with an ellipsis.

## Requirements

- **FR-001**: Two more values of `[osd] show`, both off by default.
- **FR-002**: UPower and the IPC are asked only if an item or the display needs them; a reload
  changes that without reconnecting what is already there.
- **FR-003**: The commands of `[battery]` run as before, only with the item.
- **FR-004**: A new event replaces what is shown: one surface, one timer.

## Success Criteria

- **SC-001**: Readable at scales 1 and 1.5 in `default`, Frappé and Latte.
- **SC-002**: While nothing is shown, no wakeup of the bar's own.
