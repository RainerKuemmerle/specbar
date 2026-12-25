# Tasks: Forecast panel

Design: [plan.md](plan.md), contract: [data-model.md](data-model.md).

## Foundational

- [x] T001 Parse, bound and clean `panel` (data-model.md: `version`, `title`, `rows`, `footer`, cell
  `text`, `glyph`, `class`, `align`, `large`) in `src/script/panel.rs`, `Output.panel` in
  `src/script/output.rs`; unit tests with hostile content

## US2: a panel from any script (P1)

- [x] T002 [US2] Lay a panel out into a scene (blocks, shared columns, width bounds, ellipsis, room,
  colours) in `src/script/view.rs`; unit tests (FR-001, FR-007)

## US1, US3: open on a click, unchanged without (P1)

- [x] T003 [US1] Popup in `src/wayland/app/script_panel.rs`: open, pointer, close (second click,
  outside, Escape, popup_done, output or bar gone, reload, other popups); wire in
  `src/wayland/app.rs`, `keyboard.rs`, `menu.rs`, `reload.rs`, `tooltips.rs` (FR-005)
- [x] T004 [US3] Click rule in `src/wayland/app/scripts.rs`: `command` wins (FR-003, FR-004)
- [x] T005 [US1] `tests/script_panel.rs`: opening, closing each way, `command`, no panel, all edges,
  only one popup

## US4: stays true while open (P2)

- [x] T006 [US4] Follow new output: redraw, reposition, close when the content or item goes
  (`script_panel.rs`); tests in `tests/script_panel.rs` (FR-006)

## US1: the weather (P1)

- [x] T007 [US1] `examples/scripts/weather.sh`: hourly fields, `panel`, age row, source; header
  (FR-008, FR-009)
- [x] T008 [US1] `tests/weather.rs`: panel content, stale, old record, hostile answer, request fields

## Polish

- [x] T009 [P] Docs: `README.md`, `docs/configuration.md`, `docs/troubleshooting.md` if a message is
  new, `CLAUDE.md` (FR-011)
- [x] T010 Screenshot by `scripts/screenshots.sh`, `docs/images/forecast.png`
- [x] T011 Rig: edges, scales, themes, long texts, Escape and clicks; wakeups of a closed panel;
  record in `quickstart.md` (FR-010)
- [x] T012 fmt, clippy, five test rounds; no process left
