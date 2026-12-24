# Feature Specification: Brightness and keep-awake

**Feature Directory**: `specs/021-brightness-keep-awake` | **Created**: 2026-12-24 | **Status**: Done
**Input**: Roadmap M11, "Brightness and keep-awake".

## User Scenarios & Testing

1. **P1** The laptop's brightness is on the bar as icon and percentage; the wheel changes it and
   cannot turn the screen black.
2. **P1** A button keeps the screen from locking and turning off, and shows clearly when it does.

## Requirements

- **FR-001** `"brightness"` shows icon and percentage, following changes made elsewhere without
  polling.
- **FR-002** A notch changes by `step` percent (at least one raw step), down only to `min`, which
  is at least 1 %. It is set without root.
- **FR-003** Without a backlight nothing is shown.
- **FR-004** `"keep-awake"` is a button, off when specbar starts, kept by a reload, switched off
  when its item is removed; on and off differ in icon, colour and background.
- **FR-005** It uses the idle-inhibit protocol, no helper program; without it the button is
  hidden.

## Success Criteria

- **SC-001** No sequence of notches sets a raw value of 0.
- **SC-002** While on, an idle-notify client of the same compositor is not told "idle".

## Assumptions

- A backlight that appears after specbar started is found at the next start.
- A driver that changes the level without telling the kernel's backlight core is not noticed
  until the next change.
- Locks on suspend or lid close are not idleness and are not inhibited.
