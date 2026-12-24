# Implementation Plan: Palette and themes

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-24

## Summary
A theme is a map from names to colour references. The configuration is built in two steps: resolve
theme, `accent` and `[palette]` into colours, then build the defaults from those colours and apply
the file's keys on top. Nothing after `config.rs` knows about themes.

## Design
- `src/theme.rs` (new, no Wayland): `ColourRef`, the built-in themes, theme files, resolution with
  a circle check, and the contrast test.
- `src/config.rs`: `Config::themed(&Palette)` replaces the literals of `Default`; every colour key
  is read as a `ColourRef` with its position and resolved against the palette.
- `src/wayland/app/reload.rs`, `src/watch.rs`: the watched set is the configuration file and the
  theme file it names, and follows that name.
- `examples/config.toml` and the guide write the roles, so that the defaults stay equal to them.
- `LICENSE.catppuccin`, installed by the Debian package.

No new dependencies.

## Constitution check
Lean: no new event source or timer; the theme file is watched by the same inotify instance.
IPC: not concerned; a theme file is bounded and validated like the configuration. Tests with the
change: theme and configuration tests, reload test; looks verified in the rig. Licence: MIT notice
kept. Pass, no deviation.

## Check (quickstart)
`cargo test`; then `scripts/screenshots.sh` (one picture per theme), and the pixel comparison with
the previous build in [quickstart.md](quickstart.md).
