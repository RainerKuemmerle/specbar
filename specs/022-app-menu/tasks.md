# Tasks: App menu

## Phase 1: Foundation
- [ ] T001 `src/config.rs`: `button.NAME.menu`, `[app_menu]` (contracts/config.md), tests
- [ ] T002 `src/desktop.rs`, `src/apps.rs`: one walk of the application directories; `listed()` with names, generic name, keywords, category and what hides an entry; tests
- [ ] T003 `src/appmenu.rs`: list, categories, tree, search, bounds (data-model.md); tests
- [ ] T004 `src/menu.rs`: parameters in a struct, header row, fixed height, shown rows; tray menus unchanged; tests

## Phase 2: US1, open and start
- [ ] T005 `src/wayland/app/menu.rs`, `appmenu.rs`, `buttons.rs`: menu sources, opening, categories, clicking, starting with token and terminal, session entries (US4)
- [ ] T006 `src/wayland/app/appmenu.rs`, `src/icons/mod.rs`: icons in steps

## Phase 3: US2, keyboard
- [ ] T007 `Cargo.toml`, `src/keymap.rs`: xkbcommon, compose, bounds; tests
- [ ] T008 `src/wayland/app/keyboard.rs`, `appmenu.rs`: keymap, modifiers, moving, search, repeat

## Phase 4: US3, changes on disk
- [ ] T009 `src/watch.rs`: whole directories; tests
- [ ] T010 `src/wayland/app/appmenu.rs`: watch after the first opening, reread, refresh an open menu

## Phase 5: Proof and documents
- [ ] T011 `tests/appmenu.rs` with `tests/common/mod.rs`: opening, starting, keys, search, scrolling, changes, reload, edges
- [ ] T012 `examples/vkeyboard.rs`: text, layouts and held keys for the rig
- [ ] T013 Rig checks and measurements in quickstart.md: looks on four edges, themes, scales, two outputs; times; wakeups; default bar unchanged; tray menus
- [ ] T014 `docs/`, `README.md`, `examples/config.toml`, `scripts/screenshots.sh`, `debian/control`, `.github/workflows/ci.yml`, `CLAUDE.md`
- [ ] T015 fmt, clippy, tests five times with rounds in parallel, no leftovers

Order: 1 → 2 → 3, 4 (independent of each other) → 5.
