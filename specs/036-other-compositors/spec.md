# Feature Specification: Other compositors

**Feature**: `036-other-compositors` | **Created**: 2026-12-26 | **Status**: Draft
**Input**: Roadmap M23.

## User Scenarios & Testing

### US1 — Popups take keys everywhere (P1)

1. **Given** sway or niri, **when** a menu, the calendar, the volume panel or a script's panel is
   open, **then** its keys work: Escape closes it, the application menu can be searched.
2. **Given** a window that had the keyboard, **when** the popup closes, **then** it has it again.
3. **Given** labwc or Wayfire, **then** nothing about focus, the taskbar or the pointer differs
   from before.

### US2 — Know what works (P1)

1. A table in the guide says, for each compositor and version tried, what works and what does not.
2. What a compositor does not offer is absent, without an error or a crash.

### US3 — Try it again (P2)

1. One script runs a test script in sway, niri, Wayfire or labwc without a screen, isolated, and
   leaves no process behind.

### Edge Cases

- The popup closes by Escape, a click elsewhere, the compositor, a reload, or with its bar.
- A popup on a second output: only that bar asks.
- A submenu opens or closes: nothing changes.
- A layer shell before version 4.

## Requirements

- **FR-001**: The surface of a bar with a popup that grabs asks for the keyboard, and gives it
  back when the popup is gone.
- **FR-002**: Tooltips and the on-screen display never ask.
- **FR-003**: No blocking, no new timer or wakeup.
- **FR-004**: `scripts/other-compositors.sh COMPOSITOR SCRIPT`.

## Success Criteria

- **SC-001**: In all four, the sequence of focused windows across opening and closing popups is
  what US1 says.
