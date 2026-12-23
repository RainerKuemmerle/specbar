# Tasks: Tray menus

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md)

## Phase 1: Foundation

- [ ] T001 Read layouts into a bounded tree, with tests, in `src/tray/menu.rs` (FR-003, FR-006)
- [ ] T002 [P] `[menu]` configuration in `src/config.rs`, `examples/config.toml` (FR-008)
- [ ] T003 Open, event, watch and change commands and notices in `src/tray/host.rs`, `mod.rs`
  (FR-001, FR-005, FR-007, FR-009)
- [ ] T004 Fake dbusmenu in `tests/common/item.rs` and host tests in `tests/tray.rs`

## Phase 2: US1, use a menu

- [ ] T005 [P] [US1] Scene, hits and scrolling of a level, with tests, in `src/menu.rs` (FR-003)
- [ ] T006 [US1] Grabbing and nested popups with input in `src/wayland/popup.rs` (FR-002)
- [ ] T007 [US1] Open, hover, click, close and activation token in `src/wayland/app/menu.rs`,
  wired in `src/wayland/app.rs`, `app/tray.rs`, `activation.rs`

## Phase 3: US2 and US3, submenus and misbehaviour

- [ ] T008 [US2] Submenus after the delay or on click, `src/wayland/app/menu.rs` (FR-004)
- [ ] T009 [US3] Changes, vanished items and bars, dismissal, `src/wayland/app/menu.rs`

## Phase 4: Polish

- [ ] T010 Menus in `examples/tray_item.rs`; rig checks at top and bottom, scales 1 and 1.5, two
  outputs; results and idle wakeups and memory in `quickstart.md`
- [ ] T011 README, `docs/`, `CLAUDE.md`, screenshot through `scripts/screenshots.sh`
