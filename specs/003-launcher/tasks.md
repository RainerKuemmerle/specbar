# Tasks: Launcher

**Input**: the documents in this directory. Unit tests are part of each module (constitution IV).

## Phase 1: Foundation

- [X] T001 Add `resvg` (no default features) and `png` to `Cargo.toml`
- [X] T002 [P] `src/asb.rs`: colour adjustment as research R4, with tests
- [X] T003 [P] `src/desktop.rs`: bounded parsing, localized name, escapes, `Exec` tokens and field
  codes, `TryExec`; tests including malformed input
- [X] T004 [P] `src/icons/theme.rs`: base directories, index parsing, inheritance, size matching
  (research R1); tests with temporary themes including cycles
- [X] T005 [P] `src/icons/decode.rs`: bounded PNG and SVG decoding and scaling (research R5); tests
  with hostile input
- [X] T006 `src/icons/mod.rs`: `Icons` with fallback image; cache bounds of data-model.md `Icon request`

## Phase 2: US1 See the launcher (P1), US4 Configure (P3)

- [X] T007 [US4] `src/config.rs`, `examples/config.toml`: keys of contracts/config.md; tests
- [X] T008 [US1] `src/launcher.rs`: load entries, `~`, warnings (FR-002, FR-003)
- [X] T009 [US1] `src/scene.rs`, `src/paint.rs`: `Op::Icon` at device pixels
- [X] T010 [US1] `src/layout.rs`: launcher geometry and hit rows (research R3); tests
- [X] T011 [US1] `src/wayland/app.rs`: pass entries and icons to layout and paint

## Phase 3: US3 Pointer feedback (P2)

- [X] T012 [US3] `src/layout.rs`: hover and pressed backgrounds and icon adjustment; tests

## Phase 4: US2 Start an application (P1)

- [X] T013 [US2] `src/launcher.rs`, `src/spawn.rs`: command for an entry (`Path`, `Terminal`,
  token variables, inherited ones removed); tests for arguments, environment and reaping
- [X] T014 [US2] `src/wayland/activation.rs`: tokens, deadline, bounds of data-model.md `Pending launch` (R6)
- [X] T015 [US2] `src/wayland/app.rs`: bind the global, launch on left click with serial and seat
- [X] T016 [US2] `examples/activate.rs`: client that activates its window with its token

## Phase 5: Verification and docs

- [ ] T017 Run quickstart.md in the headless rig, fix differences, record results there
- [ ] T018 `CLAUDE.md`, spec status, contract link from the 002 config contract
