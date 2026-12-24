# Tasks: Workspace indicator

## Phase 1: Foundation
- [ ] T001 `[workspaces]` table, `Item::Workspaces`, built-in background `cell` in `src/config.rs`, with tests (both `rows` and `columns`, ranges)
- [ ] T002 `src/indicator.rs`: cells, label cleaning, grid arithmetic, requested workspaces; unit tests

## Phase 2: See and switch (US1, US2)
- [ ] T003 [US1] [US2] Draw and hit areas in `src/layout.rs`; tests for four edges, rows and columns, narrow bar, 64 workspaces, labels
- [ ] T004 [US1] `src/wayland/app.rs` and `app/tooltips.rs`: binding, model, label widths, click, scroll, tooltip
- [ ] T005 [US1] Fake-compositor tests in `tests/indicator.rs`: without IPC, click, notches before the answer, rename, removal, tooltip, unconfigured binds nothing

## Phase 3: Marks (US3)
- [ ] T006 [US3] `mark_occupied`: IPC and toplevels without a taskbar, mark drawn, IPC message; tests in `tests/indicator.rs`

## Phase 4: Proof and documents
- [ ] T007 Rig: four edges, scales 1 and 1.5, two outputs, reconfigure, fast wheel, marks; fix what it finds
- [ ] T008 Pixel and wakeup comparison without the module
- [ ] T009 `docs/`, `README.md`, `examples/`, `CLAUDE.md`, screenshot through `scripts/screenshots.sh`
