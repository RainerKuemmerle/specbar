# Tasks: Media

Input: [spec.md](spec.md), [plan.md](plan.md), [data-model.md](data-model.md),
[research.md](research.md). Tests are required.

## Phase 1: Foundations

- [ ] T001 `Item::Media` and `[media]` (FR-001, FR-006, FR-008, FR-014) in `src/config.rs`, `examples/config.toml`, with tests in `tests/config.rs`
- [ ] T002 Players, choice and bounded texts (data-model.md `Player`, FR-007, FR-010) with unit tests in `src/media/mod.rs`
- [ ] T003 The bus future: discovery, owners, signals, reads, exclusions, `playerctld`, commands, reconnect (FR-005, FR-008 to FR-013) in `src/media/bus.rs`

## Phase 2: US1 and US2, the item (MVP)

- [ ] T004 [US1] A drawn caption shared with scripts and the symbols play and pause in `src/layout.rs`, `src/symbols.rs`
- [ ] T005 [US1] Face, tooltip, start and reload in `src/wayland/app/media.rs` and `app.rs`, `app/tooltips.rs`, `app/reload.rs` (FR-002 to FR-004)
- [ ] T006 [US2] Click and wheel gestures in `src/wayland/app/media.rs`, `app.rs` (FR-005, FR-006)

## Phase 3: US3 and US4, tests

- [ ] T007 Made-up player in `tests/common/mpris.rs` and `examples/fake_player.rs`
- [ ] T008 [US3] [US4] `tests/media.rs`: choice, exclusions, playerctld, shared owner, restart, hostile values, many players, hung, flood, bus lost and back, no bus, idle (SC-001 to SC-003)
- [ ] T009 [US2] Item tests with the fake compositor: hidden, shown, click, wheel gesture, tooltip in `tests/media_item.rs`

## Phase 4: Documentation and checks

- [ ] T010 `docs/configuration.md`, `docs/troubleshooting.md`, `docs/from-tint2.md`, `README.md`, `CLAUDE.md` (FR-015)
- [ ] T011 Made-up player in `scripts/screenshots.sh`, `docs/images/`
- [ ] T012 Rig checks, wakeups and memory per [quickstart.md](quickstart.md), results recorded
- [ ] T013 fmt, clippy, repeated full test runs, clean up

Order: T001 to T003, T004 to T006, T007 to T009, then the rest.
