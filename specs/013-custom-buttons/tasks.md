# Tasks: Custom buttons

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md)

## Phase 1: Foundation

- [X] T001 `[button.NAME]`, `button:` in `panel.items` and `launcher.apps`, errors with tests, in
  `src/config.rs` (US3, FR-001)

## Phase 2: US1 and US2

- [X] T002 [US1] Faces and button boxes in `src/layout.rs`, `src/wayland/app.rs` (FR-002, FR-003)
- [X] T003 [US2] Buttons among the launcher's icons, same files
- [X] T004 [US1] Click, wheel and tooltip in `src/wayland/app/buttons.rs`, `app/tooltips.rs`;
  `tests/buttons.rs` with the running bar

## Phase 3: Polish

- [X] T005 Rig checks: in the launcher and alone, hover and pressed, scales 1 and 1.5; results in
  `quickstart.md`
- [X] T006 [P] README, `docs/`, `CLAUDE.md`
- [X] T007 Screenshots through `scripts/screenshots.sh`
