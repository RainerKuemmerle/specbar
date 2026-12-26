# Feature Specification: Horizontal battery

**Created**: 2026-12-26 | **Status**: implemented (roadmap M24)

The battery that specbar draws can lie on its side, so that its level is easier to read on a
narrow vertical bar.

## Requirements

- **FR-001**: `orientation` in `[battery]`: `"vertical"` (default) or `"horizontal"`. Another
  value is the usual configuration error, with line and key.
- **FR-002**: Upright, the pixels are those from before.
- **FR-003**: Horizontal: cap on the right, filled from left to right to the level, to the nearest
  pixel; above 0 % something is filled, below 100 % something is empty.
- **FR-004**: Bolt and plug lie on it with a gap, as on the upright one; low and critical colours
  are unchanged.
- **FR-005**: Case, cap and filling are on whole physical pixels, at any size and scale.
- **FR-006**: It takes the width of a vertical bar and the height of the line in a horizontal one;
  its item in a vertical bar is no taller than it needs.
- **FR-007**: It applies wherever specbar draws the battery, also for a glyph that no font has.
  With glyphs the key has no effect and is no error.
- **FR-008**: Applied on reload, and on the bar of every monitor.

## Out of scope

The battery on the on-screen display (M25). A percentage beside the battery: the bar has none,
the tooltip tells it.
