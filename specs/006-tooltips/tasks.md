# Tasks: Tooltips

**Input**: the documents in this directory. Unit tests are part of each module (constitution IV).

## Phase 1: Foundation

- [X] T001 [P] `src/config.rs`, `examples/config.toml`: contracts/config.md (`[tooltip]`,
  `clock.tooltip`); tests
- [X] T002 [P] `src/text.rs`, `src/scene.rs`, `src/paint.rs`: visual order of right-to-left, colour
  glyphs, text alignment, glyph cache trim (research R4); tests
- [X] T003 [P] `src/tooltip.rs`: data-model.md `Prepared text` and `Hover`; wrapping and the scene
  with its size (FR-002, FR-005); tests
- [X] T004 `src/wayland/canvas.rs`, `bar.rs`: take buffers and drawing out of the bar

## Phase 2: US1 Read what an item is (P1)

- [X] T005 [US1] `src/wayland/popup.rs`: popup, positioner, configure, reposition or recreate,
  empty input region (data-model.md `Popup`; research R2, R3, R5)
- [X] T006 [US1] `src/wayland/app.rs`: bind `xdg_wm_base` and answer pings; text of an item
  (title, launcher name, `+N` titles, clock); keep the popup up to date; delay timer (FR-001,
  FR-003, FR-009)
- [X] T007 [US1] `src/wayland/app.rs`: the alarm ticks each second only while the clock's tooltip
  shows seconds (FR-007)

## Phase 3: US2 Never in the way (P1)

- [X] T008 [US2] `src/wayland/app.rs`: dismissal by button, wheel and `popup_done`; item or bar
  gone (data-model.md `Hover`)
- [X] T009 [US2] `tests/tooltips.rs`, `tests/common/session.rs`: show, replace, update, hide,
  delays, click, `popup_done`, window closed, bar gone, no `xdg_wm_base`

## Phase 4: US3 Titles cannot break it (P2)

- [X] T010 [US3] Rig: hostile and multi-script titles (quickstart.md 2); fix what shows

## Phase 5: Polish

- [X] T011 Rig checks of quickstart.md, comparison with tint2, wakeups and RSS; record the results
- [X] T012 `CLAUDE.md`: modules and how to add a tooltip
