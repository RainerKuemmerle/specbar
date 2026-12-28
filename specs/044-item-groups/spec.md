# Feature Specification: Several items in one box

**Feature**: `044-item-groups` | **Created**: 2026-12-28 | **Status**: Implemented
**Input**: Roadmap M31.

## User Scenarios & Testing

### US1 — One box for items that belong together (P1)

1. **Given** `[group.NAME]` with `items`, and `"group:NAME"` in `panel.items` or in the `items` of a
   `[[monitor]]`, **then** those items share one box and have none of their own, also where the file
   sets one for the module. The cells inside them (tray icons, launcher, buttons, workspaces) stay.
2. **Given** a click, the wheel, a resting pointer or a popup on a member, **then** all works as
   outside a group, beside that member.
3. **Given** the pointer on a member that is one box of its own, **then** that member is marked, not
   the group.
4. **Given** a member with nothing to show, **then** it takes no space; a group of such members is
   not drawn and takes none.

### US2 — Nothing changes without it (P1)

A file without a group gives the same pictures to the pixel.

### US3 — Mistakes are told (P2)

A missing group, empty `items`, a taskbar or group inside, an unknown item are mistakes; an unused
group and an item that is on the bar twice through a group are warnings.

### Edge Cases

- A group on any edge, at fractional scales, with sizes that follow the bar, per monitor.
- Padding and spacing up to 1000, a group larger than the bar: cut off, nothing fails.
- A click in the padding or between members does nothing.
- A reload that adds, removes, reorders or renames a group, also with a popup open.

## Requirements

- **FR-001**: `[group.NAME]`: `items` (required), `background` (default `"box"`), `padding`
  (`[x, y]`, 0 to 1000), `spacing` (0 to 1000). Names are letters, digits, `-` and `_`.
- **FR-002**: Everything that depends on what is shown (starting, watching, ticking) sees members.
- **FR-003**: No new dependency, no new timer.

## Out of scope

The taskbar or a group in a group; a key for the mark of a member (it is the background `item`).
