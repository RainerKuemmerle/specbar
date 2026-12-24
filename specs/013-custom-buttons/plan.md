# Implementation Plan: Custom buttons

**Branch**: on `main` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md) |
**Research**: [research.md](research.md)

**Language**: Rust 2024. **No new dependency.**

## Constitution Check

- **I**: nothing to wait for; no timer, no wakeup, drawn with the rest.
- **II**: input is the user's own file; validated, with line and key in the errors.
- **III**: activation through `xdg_activation_v1`, as the launcher.
- **IV**: config errors and drawing as units, clicks and the wheel against the fake compositor.

## Design

- `[button.NAME]`: `icon` or `glyph` (+ `font`, `color`), `command`, `middle_command`,
  `right_command`, `scroll_up_command`, `scroll_down_command`, `tooltip`.
- `Item::Buttons(n)` in `panel.items`, from `"button:A,B"`; `n` indexes `Config::button_boxes`.
- `launcher.apps` keeps strings; a `button:` one stands for buttons.
- A cell is a `Face`: an icon by name, or a glyph. Launcher and button boxes are drawn by one
  function, with the launcher's settings (`src/layout.rs`).
- `src/wayland/app/buttons.rs`: what a click and the wheel run.
