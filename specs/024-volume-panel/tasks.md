# Tasks: Volume panel

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[data-model.md](data-model.md)

## Phase 1: Foundation

- [X] T001 Parse and write sources, streams and the server's default source by version, bounded
      (data-model.md `Device`, `Recorder`), with unit tests of cuts, flips and versions:
      `src/volume/protocol.rs`
- [X] T002 Devices of both kinds, pending changes per device, default choice, one write in flight
      (data-model.md `Change`), unit tests: `src/volume/mod.rs`
- [X] T003 Wants, subscription mask, cycles of queries, writes, moves of streams:
      `src/volume/client.rs`
- [X] T004 Fake server with sources, streams, defaults and moves; client tests (lists, live
      plug and unplug, masks, malformed lists, choice and moves, latest wins):
      `tests/common/pulse.rs`, `tests/volume.rs`

## Phase 2: US1-US4, the panel

- [X] T005 [US1] `command` defaults to "", new `mixer_command`, `slider_color`, `track_color`:
      `src/config.rs`, `examples/config.toml`, `examples/tint2.toml`
- [X] T006 [US1] Microphone symbol for fonts without the glyph: `src/symbols.rs`
- [X] T007 [US1][US2][US3][US4] Size, scene and hits by identity, list scrolling, unit tests:
      `src/volume/view.rs`
- [X] T008 [US1][US2][US3][US4] Popup, open and close, drag, wheel, keys and repeat, resize,
      closing with device, bar, configuration: `src/wayland/app/volume_panel.rs`,
      `src/wayland/app.rs`, `keyboard.rs`, `tooltips.rs`, `reload.rs`
- [X] T009 [US1][US2][US4] Popup tests against the fake compositor and server:
      `tests/volume_panel.rs`

## Phase 3: US5, microphone in use

- [X] T010 [US5] Item `microphone-in-use`, table `[microphone_in_use]`, its recorders, tooltip
      and click: `src/config.rs`, `src/layout.rs`, `src/wayland/app/volume.rs`
- [X] T011 [US5] Test of the item: `tests/volume_panel.rs`

## Phase 4: Checks and documents

- [X] T012 Rig with private PulseAudio and pipewire-pulse (null sinks and sources only): lists,
      choice, moves, recording, `quickstart.md`
- [X] T013 Rig pictures: four edges, scales 1 and 1.5, default, Frappé, Latte; drag out of the
      panel; `quickstart.md`
- [X] T014 Wakeups and memory, closed, in a release build; `quickstart.md`
- [X] T015 README, `docs/configuration.md`, `docs/troubleshooting.md`, CLAUDE.md layout,
      `scripts/screenshots.sh` and images
- [X] T016 fmt, clippy, full test runs repeatedly, no processes or files left

## Dependencies

T001-T004, then T005-T009, then T010-T011; T012-T016 last.
