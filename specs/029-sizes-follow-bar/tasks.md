# Tasks: Sizes that follow the bar

## Foundation
- [x] T001 `src/sizes.rs`: `Sizes::{length, points}` and `fit`, with unit tests (identity at 42, limits, rounding, floors)

## US1 One number, US2 set sizes stay, US3 nothing changes at 42
- [x] T002 [US1] `src/config.rs`: defaults from `Sizes`; tests for set versus unset and the range
- [x] T003 [US1] `src/layout.rs`: tests that launcher, tray, tasks and paging work from size 24 to 120 on both directions
- [x] T004 [US3] `examples/config.toml` without pinned sizes; test in `tests/config.rs`

## US4 Family only
- [x] T005 [US4] `src/config.rs`: `FontSpec`, fonts without a size everywhere, clock lines; tests

## US5 Per monitor
- [x] T006 [US5] `src/config.rs`: a configuration per section of another size or direction; tests
- [x] T007 [US5] `src/text.rs`, `src/wayland/app*.rs`: draw each bar with its section's config; per monitor and after a reload tested in `tests/buttons.rs`

## Narrow bars
- [x] T008 [US1] Clock lines fitted in `src/wayland/app.rs`; `src/volume/view.rs` panel glyph

## Polish
- [x] T009 Old and new pixels at 42 (`quickstart.md` 1)
- [x] T010 Rig checks 2 to 4, record results
- [x] T011 README, `docs/configuration.md`, `docs/from-tint2.md`, `CLAUDE.md`, screenshot in `scripts/screenshots.sh`
- [x] T012 fmt, clippy, stability rounds, processes gone
