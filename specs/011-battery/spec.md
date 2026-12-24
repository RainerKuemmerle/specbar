# Feature Specification: Battery

**Created**: 2026-12-24 | **Status**: Implemented features are ticked in tasks.md | **Input**:
roadmap M7. Reference: `battery_*` and `ac_*` of the tint2rc for behaviour, the waybar `battery`
module for the look (roadmap decision).

## User Scenarios & Testing

### User Story 1 - See the battery (P1)

One icon between tray and clock shows level and charging state, updated as they change.

1. **Given** a discharging battery, **then** the icon is one of ten level glyphs, green, orange at
   10 % and below, red at 5 % and below.
2. **Given** it charges, **then** the charging glyph; **given** it is on mains, neither charging nor
   full, the plugged glyph. Both green. A battery that is full, or at 100 % on mains, shows the full level
   glyph.
3. **Given** the pointer on it, **then** a tooltip gives percentage, state and time remaining or
   time until full, and follows changes while open.
4. **Given** no laptop battery (only a mouse's, say), **then** nothing is shown, not even spacing.

### User Story 2 - Be warned (P1)

1. **When** a discharging battery is at 10 % or less, **then** `notify-send -u critical "Battery
   low"` runs once; again only after charging, mains power, or a level of 15 % or more.
2. **Given** the bar starts with the battery already low and discharging, **then** it runs once.
3. **When** mains power is connected or disconnected, **then** the matching command runs once, not
   once per monitor, and not at startup or when UPower comes back.

### User Story 3 - A missing or misbehaving UPower (P2)

1. **Given** no UPower or no system bus, **then** the bar runs without a battery, and shows it when
   UPower appears, without polling.
2. Values out of range, not a number, unknown states and absurd times never end the bar.

## Edge Cases

- Several laptop batteries; a battery removed or added; a wireless device's battery.
- Suspend and resume: what was warned stays warned; a level that fell below 10 % meanwhile warns on
  the first update; mains changed meanwhile runs its command once.
- UPower restarts while the battery is low: no second warning.

## Requirements

- **FR-001** Only batteries that power the machine and are present count. Several are combined:
  level by energy, or their mean without it.
- **FR-002** Look and thresholds, glyphs, font, colours and background MUST be configurable;
  defaults look like the waybar module, background 2 and padding 1 1.
- **FR-003** All commands MUST be configurable, `""` for none, and run detached; a left click
  command exists and is none by default.
- **FR-004** The bar MUST NOT poll, MUST redraw only if icon or colour change, and MUST NOT start
  UPower more than once.

## Success Criteria

- Idle wakeups come only from the clock and UPower's own signals.
- One event, one command, on any number of monitors.

## Assumptions

- Mains power is UPower's `OnBattery`.
- Commands run, and UPower is asked, only if `battery` is in `panel.items`; the warning and the
  mains commands need a laptop battery, as in tint2.
- `battery_full_cmd` is empty in the reference and is not offered.
- Without the Nerd Font the glyphs are missing; documented, no fallback drawing.
