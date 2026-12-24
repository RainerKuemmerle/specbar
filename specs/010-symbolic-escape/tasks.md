# Tasks: Symbolic icons and Escape

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md)

## Phase 1: US1, symbolic icons (independent)

- [x] T001 [US1] Fall back to `NAME-symbolic`, with tests, in `src/icons/theme.rs` (FR-001)
- [x] T002 [US1] Recolour symbolic files, keeping the classes, in `src/icons/decode.rs`; colour in
  `Icons::get` and its cache key, tests, in `src/icons/mod.rs` (FR-002, FR-003)
- [x] T003 [US1] Colour through `src/scene.rs`, `paint.rs`, `layout.rs`, `menu.rs`;
  `panel.symbolic_icon_color` in `src/config.rs`

## Phase 2: US2, Escape (independent)

- [x] T004 [US2] `wl_keyboard` in `src/wayland/app/keyboard.rs`; close one level in
  `src/wayland/app/menu.rs` (FR-004, FR-005)
- [x] T005 [US2] Test against the fake compositor in `tests/`
- [x] T006 [US2] `examples/vkeyboard.rs`

## Phase 3: Polish

- [x] T007 Rig checks (icons; Escape and typing) recorded in `quickstart.md`
- [x] T008 README, `docs/configuration.md`, example config, `CLAUDE.md`
