# Tasks: Palette and themes

## Foundation
- [ ] T001 Screenshots of the previous build, default and tint2 example, scales 1 and 1.5 (quickstart.md)
- [ ] T002 `src/theme.rs`: ColourRef, built-in themes, theme files, resolution; unit tests
- [ ] T003 `src/config.rs`: defaults from a palette, every colour key accepts a name; tests

## US1 One line changes the look
- [ ] T004 [US1] `theme`, `accent`, light hover default in `src/config.rs`; contrast test in `src/theme.rs`
- [ ] T005 [US1] `LICENSE.catppuccin`, `debian/copyright`, `debian/specbar.install`

## US2 A colour named once
- [ ] T006 [US2] `examples/config.toml` uses roles; `examples/tint2.toml` commented theme line

## US3 Own themes
- [ ] T007 [US3] Watch the theme file: `src/watch.rs`, `src/wayland/app/reload.rs`; test in `tests/reload.rs`

## Polish
- [ ] T008 `docs/`, `README.md`, `CLAUDE.md`, `tests/docs.rs` (top-level keys)
- [ ] T009 `scripts/screenshots.sh`: one picture per theme; look at every image
- [ ] T010 Pixel comparison with T001, rig check of popups per theme, checks of quickstart.md
