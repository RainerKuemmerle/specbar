# Implementation Plan: Symbolic icons and Escape

**Branch**: on `main` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md) |
**Research**: [research.md](research.md)

**Language**: Rust 2024. **New dependency**: none for the bar; `wayland-protocols-misc` for the
rig's virtual keyboard example only (dev-dependency; same project as the other protocol crates).

## Constitution Check

- **I**: keys arrive only while a menu has the grab; no timer, no new wakeups when idle.
- **II**: the keymap is ignored; icon files keep their limits.
- **III**: wl_keyboard and the xdg_popup grab.
- **IV**: unit tests for lookup, recolouring, cache and Escape; the real grab in the rig.

## Design

```text
src/icons/theme.rs      find(): the exact name, then NAME-symbolic
src/icons/decode.rs     recolouring of a symbolic file
src/icons/mod.rs        get(.., color); the colour is part of the cache key
src/scene.rs            Op::Icon and Op::Image carry the colour
src/config.rs           panel.symbolic_icon_color
src/wayland/app/keyboard.rs   wl_keyboard per seat; Escape -> App::escape()
src/wayland/app/menu.rs       Menus: escape closes one level
examples/vkeyboard.rs   sends keycodes in the rig
```

Escape in a popup added later is one more arm in `App::escape`.
