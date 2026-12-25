# Tasks: Sizes that follow the bar

## Foundation
- [ ] T001 `src/sizes.rs`: `Sizes::{length, points}` and `fit`, with unit tests (identity at 42, limits, rounding, floors)

## US1 One number, US2 set sizes stay, US3 nothing changes at 42
- [ ] T002 [US1] `src/config.rs`: defaults from `Sizes`; tests for set versus unset and the range
- [ ] T003 [US1] `src/layout.rs`: tests that launcher, tray, tasks and paging work from size 24 to 120 on both directions
- [ ] T004 [US3] `examples/config.toml` without pinned sizes; test in `tests/config.rs`

## US4 Family only
- [ ] T005 [US4] `src/config.rs`: `FontSpec`, fonts without a size everywhere, clock lines; tests

## US5 Per monitor
- [ ] T006 [US5] `src/config.rs`: a configuration per section of another size or direction; tests
- [ ] T007 [US5] `src/text.rs`, `src/wayland/app*.rs`: draw each bar with its section's config; `tests/monitors.rs` and `tests/reload.rs`

## Narrow bars
- [ ] T008 [US1] Clock lines fitted in `src/wayland/app.rs`; `src/volume/view.rs` panel glyph

## Polish
- [ ] T009 Old and new pixels at 42 (`quickstart.md` 1)
- [ ] T010 Rig checks 2 to 4, record results
- [ ] T011 README, `docs/configuration.md`, `docs/from-tint2.md`, `CLAUDE.md`, screenshot in `scripts/screenshots.sh`
- [ ] T012 fmt, clippy, stability rounds, processes gone
