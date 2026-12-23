# Tasks: Taskbar, one flat list

**Input**: the documents in this directory. Unit tests are part of each module (constitution IV).

## Phase 1: Foundation

- [ ] T001 `src/windows.rs`: model, bounds, atomic `done`, order, parents, last active, as
  data-model.md `Window.app_id`, `Window.title`, `Window.parent` and
  `Task` (FR-003, FR-004); tests including odd orders and parent loops
- [ ] T002 `src/config.rs`, `examples/config.toml`: keys of contracts/config.md; tests
- [ ] T003 `src/wayland/toplevels.rs`, `src/wayland/app.rs`: bind the manager, feed the model,
  handle `closed` and `finished` (FR-002, FR-003)

## Phase 2: US1 See the windows (P1)

- [ ] T004 [US1] `src/layout.rs`: draw a list of tasks into a box; geometry of research R1;
  `ItemId.group`; hit rows; tests
- [ ] T005 [US1] `src/wayland/app.rs`: task list per redraw, redraw only when it changes (FR-009)
- [ ] T006 [US1] `examples/toplevels.rs`: rig client: open, title, appid, parent, close; logs
  its states and close requests

## Phase 3: US2 Mouse (P1)

- [ ] T007 [P] [US2] `src/pointer.rs`: notches from value120, discrete and continuous axes
  (research R5); tests
- [ ] T008 [US2] `src/wayland/app.rs`, `toplevels.rs`: actions per button and notch, no request for
  a state already reached, `set_rectangle` (FR-007, FR-008); hover re-evaluated after layout
- [ ] T009 [US2] `tests/taskbar.rs`: actions, vanishing windows, hostile event orders, `finished`,
  missing protocol, no redraw on title changes

## Phase 4: US3 Icons (P2)

- [ ] T010 [P] [US3] `src/desktop.rs`: `Icon` and `StartupWMClass` of a file; tests
- [ ] T011 [US3] `src/apps.rs`: lazy bounded index, matching of research R3, rebuild after
  installations, limits of data-model.md `Application index` (FR-010); `src/icons/`: whether a name exists, larger cache; tests

## Phase 5: US4 Many windows (P2), US5 Configure (P3)

- [ ] T012 [US4] `src/layout.rs`: shrinking, pages, `+N` and its click; tests

## Phase 6: Verification and docs

- [ ] T013 Run quickstart.md in the rig, including idle wakeups with windows open (SC-004), fix
  differences, record results there
- [ ] T014 `CLAUDE.md`, config contract links, spec status

## Dependencies

T001 before T003; T002 before T004; US2 and US3 need Phase 2; T012 needs T004.
