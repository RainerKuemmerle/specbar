# Tasks: Keyboard layout

`F` is the fork's worktree, `../labwc-keyboard-layout`.

## Phase 1: Setup

- [x] T001 Branch `rainer/ipc-keyboard-layout` and worktree F from `rainer/ipc`
- [x] T002 Build F as it is, with `-Dtest=enabled`, in F/build; `t/ipc.c` passes

## Phase 2: The compositor (all stories need it; FR-001..006)

- [x] T003 F/src/ipc.c, F/include/ipc.h: one bit per subscribed event; `["input"]`
- [x] T004 F/src/ipc.c: `GET_INPUTS` as contracts/ipc.md, physical keyboards only
- [x] T005 F/src/ipc.c, F/src/seat.c, F/src/input/keyboard.c: `ipc_input_changed()`, one `input` event
      per change
- [x] T006 F/src/ipc.c: `RUN_COMMAND`; list the differences from sway in the header comment
- [x] T007 F/t/ipc.c: the new messages, refused commands, `window` only to subscribers, a client that
      leaves; `scripts/check`; commits in the branch's style
- [x] T008 A second build with address and undefined sanitizers; its tests pass

## Phase 3: US1, the layout on the bar (P1; FR-007, 008, 011, 012, 014)

- [x] T009 [US1] src/ipc/protocol.rs: parse keyboards and events (data-model.md, Layouts)
- [x] T010 [US1] src/ipc/client.rs: wanted subscriptions, replies awaited, `Update::Layouts`; tests in
      tests/ipc.rs, also a compositor that refuses `input`
- [x] T011 [P] [US1] src/xkb.rs: short names from the XKB registry, unit tests (data-model.md,
      Registry); Cargo.toml: `roxmltree`
- [x] T012 [US1] src/config.rs, examples/config.toml: `Item::KeyboardLayout`,
      `[keyboard_layout]` (background, padding, font, color, tooltip, names)
- [x] T013 [US1] src/layout.rs, src/wayland/app/layouts.rs, src/wayland/app.rs, reload.rs: the item,
      its connection and its loss

## Phase 4: US2, switching (P1; FR-003, 010)

- [x] T014 [US2] protocol.rs, client.rs: `switch`, one in flight and one waiting; tests
- [x] T015 [US2] src/wayland/app.rs, layouts.rs: click and wheel

## Phase 5: US3 and US4, tooltip and own names (P2; FR-008, 009)

- [x] T016 [US3] src/wayland/app/tooltips.rs: the full name
- [x] T017 [US4] `names` applied by full name, then XKB name
- [x] T018 [US1] tests/keyboard_layout.rs: the item with the made-up compositor and IPC: hidden
      cases, events, click, wheel, tooltip, reload, loss (four edges: a unit test in src/layout.rs;
      two outputs: the rig)

## Phase 6: Checks and documents (FR-013; SC-001..003)

- [x] T019 Rig, per quickstart.md: key, click, wheel, reconfigure, window switching, virtual
      keyboard, all edges, scale 1.5, two outputs, themes; old fork and plain labwc; the sanitizer
      build; default panel pixel-identical; idle wakeups; results in quickstart.md
- [x] T020 [P] README.md, docs/configuration.md, docs/troubleshooting.md, CLAUDE.md
- [x] T021 scripts/screenshots.sh and docs/images/: a picture of the item
- [ ] T022 fmt, clippy, tests five times, no leftovers, ../labwc unchanged
