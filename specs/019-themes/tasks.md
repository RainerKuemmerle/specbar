# Tasks: Palette and themes

## Foundation
- [x] T001 Screenshots of the previous build, default and tint2 example, scales 1 and 1.5 (quickstart.md)
- [x] T002 `src/theme.rs`: ColourRef, built-in themes, theme files, resolution; unit tests
- [x] T003 `src/config.rs`: defaults from a palette, every colour key accepts a name; tests

## US1 One line changes the look
- [x] T004 [US1] `theme`, `accent`, light hover default in `src/config.rs`; contrast test in `src/theme.rs`
- [x] T005 [US1] `LICENSE.catppuccin`, `debian/copyright`, `debian/specbar.install`

## US2 A colour named once
- [x] T006 [US2] `examples/config.toml` uses roles; `examples/tint2.toml` commented theme line

## US3 Own themes
- [x] T007 [US3] Watch the theme file: `src/watch.rs`, `src/wayland/app/reload.rs`; test in `tests/reload.rs`

## Polish
- [x] T008 `docs/`, `README.md`, `CLAUDE.md`, `tests/docs.rs` (top-level keys)
- [x] T009 `scripts/screenshots.sh`: one picture per theme; look at every image
- [x] T010 Pixel comparison with T001, rig check of popups per theme, checks of quickstart.md
