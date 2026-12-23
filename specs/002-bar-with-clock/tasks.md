# Tasks: Bar with a Clock

**Input**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[contracts/config.md](./contracts/config.md), [quickstart.md](./quickstart.md)

Tests are required by the constitution; each module's unit tests are part of its task.

## Phase 1: Setup

- [ ] T001 `Cargo.toml`, `Cargo.lock`: dependencies of plan.md

## Phase 2: Foundational

- [ ] T002 `src/style.rs`: colour with opacity, background with normal, hover and pressed (FR-005)
- [ ] T003 `src/config.rs`: file format, defaults, validation per contracts/config.md (FR-003, FR-005)
- [ ] T004 `src/scene.rs`, `src/paint.rs`, `src/text.rs`: scene in logical pixels; rasterize boxes and
  text at a scale in 120ths; font lookup with fallback; line metrics (FR-006, FR-011)

## Phase 3: US1 - see the bar and the time (P1)

**Independent test**: screenshot in the headless rig

- [ ] T005 [P] [US1] `src/clock.rs`: zone from a file or `TZ`, formatted lines, next minute (FR-006, FR-007)
- [ ] T006 [P] [US1] `src/timer.rs`: cancel-on-set real-time timer and zone file watch (FR-007)
- [ ] T007 [US1] `src/layout.rs`: items along the bar, clock and filling item, scene (FR-002, FR-008)
- [ ] T008 [US1] `src/wayland/{mod,app,bar,shm}.rs`: globals without roundtrip, a bar per output,
  scale, buffers, closed surfaces (FR-001, FR-010, FR-011)
- [ ] T009 [US1] `src/event_loop.rs`, `src/lib.rs`, `src/error.rs`, `tests/dbus_on_loop.rs`: other
  event sources on the loop; missing protocol diagnostic

## Phase 4: US2 - click the clock (P2)

**Independent test**: virtual pointer in the headless rig

- [ ] T010 [P] [US2] `src/pointer.rs`: hit testing and hover, pressed, click (FR-008)
- [ ] T011 [P] [US2] `src/spawn.rs`: detached command, reaping (FR-009)
- [ ] T012 [US2] `src/wayland/app.rs`: seat and pointer events, cursor, SIGCHLD

## Phase 5: US3 - configure the look (P2)

**Independent test**: `cargo test --test config`

- [ ] T013 [US3] `src/main.rs`: `-c`/`--config`, default path, diagnostics (FR-003, FR-004)
- [ ] T014 [P] [US3] `examples/config.toml` and `tests/config.rs`: defaults match the example; bad
  files name line and key; arguments (SC-004)

## Phase 6: Polish

- [ ] T015 [P] `CLAUDE.md`: modules, rules, tint2 in the rig
- [ ] T016 Run the three checks
- [ ] T017 Run the checks of `specs/002-bar-with-clock/quickstart.md`, fix what they show, record results

## Dependencies

T001 → T002 → T003, T004 → US1 (T005, T006, T007 → T008 → T009) → US2 → US3 → Polish.

## Implementation Strategy

US1 first (the MVP), then input, then the file and command line.
