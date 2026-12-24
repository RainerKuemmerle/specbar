# Tasks: Any edge

## Phase 1: Configuration (US4)
- [X] T001 [US4] `Edge`, `panel.position`, `panel.size` (with `width` as alias), `clock.horizontal_lines` in `src/config.rs`, with tests

## Phase 2: Layout (US1, US3)
- [X] T002 [US1] Axis frame in `src/layout.rs`: panel, launcher, buttons, tray, flat and per-workspace taskbar; tests for four edges and hit areas
- [X] T003 [US3] Horizontal battery, volume, clock and `+N` with measured widths in `src/layout.rs` and `src/wayland/app.rs`, with tests

## Phase 3: Surfaces and popups (US1, US2)
- [X] T004 [US1] Edge and size per `Bar`: anchors, size, exclusive zone, configure (`src/wayland/bar.rs`, `src/wayland/app.rs`)
- [X] T005 [US2] `beside` and positioner by edge (`src/wayland/popup.rs`); tooltips, calendar, menus and submenu anchors
- [X] T006 [US2] Output height for menus in horizontal bars, and tray click coordinates, on every edge
- [X] T007 [US1] [US2] Fake-compositor tests: anchors and popup positioners on all four edges (`tests/edges.rs`)

## Phase 4: Proof and documents
- [ ] T008 Rig: all edges, scales 1 and 1.5, small outputs, maximized window; fix what it finds
- [ ] T009 Pixel comparison of the left bar with the old build
- [ ] T010 README, `docs/`, `examples/`, `CLAUDE.md`, screenshots with a horizontal bar
