# Implementation Plan: Battery details

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-25

## Summary

The drawing in `src/symbols.rs` gets one battery for all states; `icons = []` selects it; the
tooltip gets a line per battery. No new dependency, no new event source, no timer.

## Constitution Check

Lean: nothing polled, redraws only when the scene or tooltip differ. IPC: UPower's values are
already checked and bounded (8 batteries). Tests ship with the change. No deviation.

## Design

- **Symbols**: `Battery(percent)`, `Charging { percent, sign }`, `Plugged { percent, sign }`. The
  battery is drawn in its own square of whole pixels (0.95 of the room), then copied: clearing the
  gap must not clear the item's background.
- **The sign** lies on the fill in its own colour. A gap of at least 1 px is cut out of the fill,
  not out of the case. See Research.
- **Config**: `icons` may be empty. `charging_icon` and `plugged_icon` become optional in
  `Config`: `None` (only with `icons = []` and not set) means drawn. `sign_color` is new.
- **Tooltip**: `Snapshot::tooltip()` in `src/battery/mod.rs` writes the total and, for two or
  more, the lines; the order is `upower.rs`'s sort by object path. The bar keeps the text next to
  the reading and marks itself dirty when either changes.

## Research

- **Gap: yes.** Measured with prototype pictures at squares of 11 to 36 px. Without it a sign of
  the text colour all but disappears on a light fill (Frappé: text on green about 1.1:1, Latte
  about 1.6:1). With it the sign stands on the bar's surface, where the text colour is readable
  by the themes' own test.
- **Sign sizes**: narrow (a third of the square), so that the fill shows at both sides at every
  level. A wide one hid the level.
- **Plug**: two pins, body, cord on whole pixels, inside the battery. Its pins and symmetry tell
  it from the slanted bolt.
- **Colour role**: `text`, no new role: themes of users have it, and it already contrasts with
  the surface.

## Project Structure

`src/symbols.rs`, `src/config.rs`, `src/battery/mod.rs`, `src/wayland/app/battery.rs`,
`tests/battery.rs`, `tests/common/upower.rs` (unchanged if it serves), README, `docs/`,
`examples/config.toml`.
