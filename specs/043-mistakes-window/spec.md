# Feature Specification: The mistakes of the configuration in a window

**Feature**: `043-mistakes-window` | **Created**: 2026-12-27 | **Status**: Implemented
**Input**: Roadmap M30.

## User Scenarios & Testing

### US1 — See all mistakes (P1)

1. **Given** a running bar with the sign, **when** the sign is clicked with the left button, **then**
   a window opens beside the bar of that sign, on any edge, with each mistake as `--check` writes
   it: file, line and column, key, the line with carets under the wrong part, and what was perhaps
   meant, in a font of fixed width.
2. **Given** the open window, **then** another click on the sign, Escape, or a click elsewhere closes
   it. It never opens by itself.
3. **Given** more mistakes than fit, **then** the window shows whole mistakes only, says how many
   more there are (or "at least" as many) and gives the command that shows all.

### US2 — Follow the file (P1)

With the window open, another save with other mistakes changes it in place; a right file closes
it, also one that says what is already in use.

### Edge Cases

- A small output (800x480), a long path, a long line, hundreds of mistakes: the window fits; the
  first mistake is always there, shortened if need be, and never without its carets.
- Japanese, combining characters, emoji, right-to-left text, tabs: the carets are under what is
  wrong.
- Control and bidirectional characters are replaced before they are drawn.
- The file is removed; a theme file in use becomes wrong or right; several saves at once.
- A compositor whose popups cannot be moved (`xdg_wm_base` below 3): the window closes when its
  size would change.

## Requirements

- **FR-001**: Only mistakes are shown, no warnings.
- **FR-002**: Right and middle clicks and the wheel on the sign do nothing, as before. A click on
  the sign reaches nothing below it.
- **FR-003**: Only one of the bar's popups is open at a time. While the window is open there is no
  tooltip.
- **FR-004**: Colours, border, radius, padding and font size are those of `[menu]`; `error:` and the
  carets have the theme's `alert`. The family is `monospace`. There is no new key.
- **FR-005**: The bar's own words are translated, with the plural forms of the language. The
  mistakes stay in English.
- **FR-006**: `--check`, what a running bar writes to standard error, the tooltip and the bar's
  pixels are as before.
