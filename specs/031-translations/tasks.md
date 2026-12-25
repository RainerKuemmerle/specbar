# Tasks: Translations

**Input**: [spec.md](spec.md), [plan.md](plan.md), [contracts/](contracts/)

## Phase 1: Foundation

- [ ] T001 `translations/en.toml`: every text of the bar with `where`, and the script words
- [ ] T002 `build.rs` and `src/i18n.rs`: `Key`, `Words` (load, check, fill, plural rules), choice
      of language and locales, unit tests
- [ ] T003 `tests/translations.rs`: every file passes the check; `Key` and `en.toml` agree

## Phase 2: US1, the bar in the user's language (P1)

- [ ] T004 [US1] `language` in `src/config.rs`, `examples/config.toml`
- [ ] T005 [US1] `App` holds `Words` (start and `apply`): battery, volume, microphone, brightness,
      keep-awake, workspace and failed-script tooltips
- [ ] T006 [US1] volume panel and application menu (categories sorted, session entries, search,
      notes) take `Words`
- [ ] T007 [US1] `.desktop` locale of launcher and menu; names of clock and calendar (FR-009)
- [ ] T008 [US1] `tests/common/mod.rs` and `scripts/headless-labwc.sh` pin the language; binary
      tests of a German tooltip, the configured language and a reload

## Phase 3: US2, translators (P2)

- [ ] T009 [US2] `translations/{de,fr,es,it,pt,nl,pl}.toml`
- [ ] T010 [US2] `scripts/translations.py`: review tables

## Phase 4: US3, example scripts (P2)

- [ ] T011 [US3] `Spec.env` in `src/script/mod.rs`, filled in `src/wayland/app/scripts.rs`
- [ ] T012 [US3] `examples/scripts/*.sh` take their words from the environment
- [ ] T013 [US3] tests in `tests/example_scripts.rs`, `tests/weather.rs`: with and without the
      variables, escaping, plural forms

## Phase 5: Polish

- [ ] T014 Docs: README, `docs/configuration.md`, `docs/translating.md`, CLAUDE.md
- [ ] T015 Screenshot through `scripts/screenshots.sh`
- [ ] T016 Rig: German, French, Polish everywhere; the others menu, panel, battery; record in
      quickstart.md
- [ ] T017 English pixels against the old binary; start-up time and memory
- [ ] T018 fmt, clippy, test rounds; Debian source check
