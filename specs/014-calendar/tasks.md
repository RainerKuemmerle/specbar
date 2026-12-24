# Tasks: Calendar

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[contracts/config.md](contracts/config.md), [quickstart.md](quickstart.md)

## Phase 1: Foundation

- [X] T001 [P] Names, first weekday and format translation of a locale in `src/locale.rs`, with
  unit tests (FR-002, FR-003); `pure-rust-locales` in `Cargo.toml`
- [X] T002 [P] Months, 6 x 7 grid and week numbers in `src/calendar/mod.rs`, with unit tests for
  New Year in several years and numberings, 53-week and leap years, first weekdays, zones that
  skip midnight or differ in date, and the ends of the range (FR-001)
- [X] T003 `[calendar]`, zones, locale and `command = "calendar"` in `src/config.rs`,
  `src/clock.rs`, with tests of errors and compatibility (US4, US5)

## Phase 2: US1 and US2 (look up, other months)

- [X] T004 [US1] Scene, fixed size and hit areas in `src/calendar/view.rs`, with tests
- [X] T005 [US1] Popup, grab, closing and no tooltips in `src/wayland/app/calendar.rs`,
  `app.rs`, `keyboard.rs`, `tooltips.rs`; clock lines and tooltip in their zones
- [X] T006 [US2] Arrows, wheel, title, keys; today at midnight

## Phase 3: US3 and US4

- [X] T007 [US3] Non-blocking, bounded serving in `src/clipboard.rs` with unit tests; data
  device, source and feedback in `src/wayland/app/calendar.rs`
- [X] T008 [US4] Further clocks, ticking with seconds only while open

## Phase 4: Tests with the fake compositor

- [X] T009 `tests/calendar.rs`: open, flip, every way of closing, midnight, zone change,
  clipboard with a reader that hangs or closes, bar gone while open

## Phase 5: Polish

- [X] T010 [P] `examples/config.toml`, README, `docs/`, `CLAUDE.md`
- [X] T011 Screenshots through `scripts/screenshots.sh`
- [X] T012 Rig checks and next to the reference program; memory and wakeups; results in `quickstart.md`
