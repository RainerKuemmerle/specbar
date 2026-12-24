# Implementation Plan: Brightness and keep-awake

**Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md) | **Date**: 2026-12-24

## Design
- `src/brightness/`: device choice, reading, inotify, the arithmetic, one `SetBrightness` call in
  flight at a time with the latest target after it. No Wayland.
- `src/wayland/app/power.rs`: faces, mouse, tooltips, inhibitors.
- `layout.rs`: volume, brightness and keep-awake share one face (glyph, optional number).
- `symbols.rs`: a sun and a cup where no font has the glyphs.

## Constitution check
Lean: event driven, nothing starts unless the item is configured, no new dependencies
(`wayland-protocols` was in). Robust input: sysfs reads are bounded; bus calls time out. Pass.
