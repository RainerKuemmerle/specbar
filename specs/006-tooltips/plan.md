# Implementation Plan: Tooltips

**Branch**: on `main` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)

## Summary

An `xdg_popup` of the bar's layer surface, placed by an `xdg_positioner`, with an empty input
region. One facility: the app names the text of an item; a small state machine decides which item's
tooltip is up; text is wrapped with `cosmic-text` and drawn by the existing painter.

## Technical Context

**Language**: stable Rust, edition 2024. **New dependencies**: none (`xdg_wm_base` is in
`wayland-protocols`, wrapping and fallback fonts in `cosmic-text`).

**Testing**: units for text preparation, wrapping bounds, the state machine and the config; the
binary against the fake compositor for the protocol (`tests/tooltips.rs`); rig for pixels.

**Constraints**: one thread; no surfaces, buffers or timers without a tooltip; titles untrusted.

## Constitution Check

- **I**: event driven; timers only while a delay runs, or the clock's tooltip shows seconds. No new
  dependency.
- **II**: D-Bus texts of M6 go through the same bounds as titles.
- **III**: `xdg_popup` and layer-shell only; optional (no `xdg_wm_base`, no tooltips).
- **IV**: tests with the change.

Re-checked after design: no deviations.

## Project Structure

```text
src/tooltip.rs          pure: prepare text, wrap, build the scene, which item's tooltip is up
src/wayland/canvas.rs   a surface with its buffers and what it shows (taken out of bar.rs)
src/wayland/popup.rs    generic xdg_popup of a layer surface and its placement (M6 menus reuse it)
src/wayland/app.rs      text of an item, updating the popup, events
src/text.rs, paint.rs   colour glyphs, visual order of right-to-left, left/right alignment
src/config.rs           [tooltip], clock.tooltip
```
