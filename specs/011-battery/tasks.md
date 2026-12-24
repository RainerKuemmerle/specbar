# Tasks: Battery

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md)

## Phase 1: Foundation

- [X] T001 Devices, combining, glyph, tooltip text and alerts, with tests, in `src/battery/mod.rs`
  (FR-001, FR-002)
- [X] T002 [P] `[battery]` and the panel item in `src/config.rs`, `examples/config.toml`
- [X] T003 The UPower future in `src/battery/upower.rs` (FR-004, US3)
- [X] T004 Fake UPower in `tests/common/upower.rs`; tests against a private bus in
  `tests/battery.rs`; no real system bus in `tests/common/mod.rs`, `scripts/headless-labwc.sh`

## Phase 2: US1, see the battery

- [X] T005 [US1] Layout in `src/layout.rs`; state, tooltip, click in `src/wayland/app/battery.rs`,
  `app/tooltips.rs`, `app.rs`

## Phase 3: US2, warnings

- [X] T006 [US2] Run the commands once per event in `src/wayland/app/battery.rs` (FR-003), with a
  test of the running bar and two outputs

## Phase 4: US3 and polish

- [X] T007 [US3] `examples/fake_upower.rs`; rig checks: levels, colours, two outputs, UPower gone
  and back, scales 1 and 1.5, waybar comparison; results in `quickstart.md`
- [X] T008 [P] README, `docs/`, `CLAUDE.md`
- [X] T009 Screenshots with a battery through `scripts/screenshots.sh`
- [X] T010 Idle wakeups and RSS of a release build in `quickstart.md`
