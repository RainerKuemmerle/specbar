# Tasks: Weather

Input: [spec.md](spec.md), [plan.md](plan.md), [data-model.md](data-model.md),
[research.md](research.md). Tests are required by the spec and the constitution.

## Phase 1: Script module (FR-010)

- [ ] T001 `glyph` of the JSON (at most 8 characters, no control characters), with unit tests, in `src/script/output.rs`
- [ ] T002 Picture order in `src/wayland/app/scripts.rs`, with a unit test of `face`'s choice
- [ ] T003 Built-in class `stale` in `dimmed` in `src/config.rs`, with a test in `tests/config.rs`

## Phase 2: US1 and US2, the item and its tooltip (MVP)

- [ ] T004 [US1] Arguments, units, programs, symbols and the `jq` record (data-model.md `KEY.json`) in `examples/scripts/weather.sh` (FR-001, FR-002, FR-005, FR-009)
- [ ] T005 [US2] Tooltip and credit in `examples/scripts/weather.sh` (FR-003)

## Phase 3: US3 and US4, considerate, private, robust

- [ ] T006 [US3] Coordinates, rounding, stamp and lock (data-model.md `KEY.tried`) in `examples/scripts/weather.sh` (FR-004, FR-006)
- [ ] T007 [US4] Age, offline retry, refusal, bounds in `examples/scripts/weather.sh` (FR-007, FR-008)
- [ ] T008 [US1] `tests/weather.rs`: made-up `curl` and clock; good, night, every code, units, missing values, malformed, truncated, huge, wrong types, refusal, offline, age, new day, clock back, unwritable cache, concurrent runs, missing programs, hourly request count (SC-001 to SC-003)

## Phase 4: Documentation and checks

- [ ] T009 [P] `docs/configuration.md` (weather section, `glyph`, `stale`), `docs/troubleshooting.md`, `README.md` (FR-012)
- [ ] T010 Made-up weather in `scripts/screenshots.sh`, `docs/images/`
- [ ] T011 Rig check per [quickstart.md](quickstart.md), pictures for review, results recorded
- [ ] T012 fmt, clippy, repeated full test runs, clean up

Order: T001 to T003, then T004 to T008, then the rest.
