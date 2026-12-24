# Tasks: Volume

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md)

## Phase 1: Foundation

- [ ] T001 No live sound server for tests or the rig: `scripts/headless-labwc.sh`,
  `tests/common/mod.rs`
- [ ] T002 Frames, tagstructs, requests and replies with tests of malformed input, in
  `src/volume/protocol.rs` (FR-001)
- [ ] T003 Percentages, balance, limits, the unconfirmed change, with tests, in
  `src/volume/mod.rs` (FR-003, US2.1-2.2)
- [ ] T004 [P] `[volume]` and the panel item in `src/config.rs`, `examples/config.toml` (FR-002,
  FR-003)
- [ ] T005 The connection in `src/volume/client.rs` (FR-004, US3); fake server
  `tests/common/pulse.rs`; `tests/volume.rs`

## Phase 2: US1 and US2

- [ ] T006 [US1] Layout in `src/layout.rs`; glyph and tooltip in `src/wayland/app/volume.rs`,
  `app/tooltips.rs`, `app.rs`
- [ ] T007 [US2] Wheel, middle and left click in `app/volume.rs`, `app.rs`; test with the running
  bar in `tests/volume.rs`

## Phase 3: US3 and polish

- [ ] T008 [US3] `examples/fake_pulse.rs`; rig checks with private PulseAudio and PipeWire:
  levels, mute, two outputs, scales 1 and 1.5, restart; results in `quickstart.md`
- [ ] T009 [P] README, `docs/`, `CLAUDE.md`
- [ ] T010 Screenshots through `scripts/screenshots.sh`
- [ ] T011 Idle wakeups and RSS of a release build in `quickstart.md`
