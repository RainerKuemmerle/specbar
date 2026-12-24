# Feature Specification: Custom buttons

**Created**: 2026-12-24 | **Status**: Implemented features are ticked in tasks.md | **Input**:
roadmap M7.5, buttons part. Reference: waybar's `custom/NAME`; tint2's
`P` (button) items.

## User Scenarios & Testing

### User Story 1 - A button of one's own (P1)

1. **Given** `[button.NAME]` with a glyph or an icon (theme name or path) and a command, and
   `"button:NAME"` in `panel.items`, **then** a box with that button is at that place.
2. It looks and behaves like a launcher icon: 24 px, `item` background, hover, pressed.
3. **When** it is left clicked, **then** the command runs detached, with an activation token.
4. Optional `middle_command`, `right_command`, `scroll_up_command`, `scroll_down_command` and
   `tooltip`.

### User Story 2 - Among the launcher icons, and several boxes (P1)

1. `"button:NAME"` in `launcher.apps` puts the button in the launcher's box, in that order.
2. `"button:A,B"` in `panel.items` is one box with both; several entries are several boxes.
3. A start menu and a screenshot button as in waybar can be written with their glyphs.

### User Story 3 - Mistakes are named (P2)

1. An unknown name, a button without icon or glyph, with both, or without a command is a
   configuration error that names the line and key.

## Requirements

- **FR-001** Buttons need no `.desktop` file and are part of the config.
- **FR-002** Button boxes use the launcher's size, spacing, padding and backgrounds.
- **FR-003** Nothing is read or run for a button that is in neither list.

## Assumptions

- Button names are letters, digits, `-` and `_`.
- A button may appear more than once.
- Commands run with `sh -c`, as `clock.command` does; only clicks give a token, the wheel has no
  serial for one.
- No tooltip by default, as the waybar buttons have none.
