# Tasks: One taskbar per workspace

**Input**: the documents in this directory. Unit tests are part of each module (constitution IV).

## Phase 1: Foundation

- [X] T001 [P] `src/workspaces.rs`: model of data-model.md `Workspace.name`, `Workspace.coordinates`,
  `Workspace.hidden`, atomic `done`, order (research R1), epoch; tests
- [X] T002 [P] `src/ipc/protocol.rs`: frame codec and tree parser (research R2, R3, R5; data-model.md
  `Tree`); tests with malformed, oversized, truncated, wrongly typed and unknown input;
  `serde_json` in `Cargo.toml`

## Phase 2: US1 See which window is where (P1)

- [X] T003 [US1] `src/windows.rs`: data-model.md `Window.place`, `Window.used`; tests
- [X] T004 [US1] `src/placement.rs`: apply a tree (research R3, R4), mismatch, boxes; a test per row
  of R4, reused ids, sticky, duplicate names
- [ ] T005 [US1] `src/config.rs`, `examples/config.toml`: contracts/config.md; test
- [ ] T006 [US1] `src/layout.rs`: boxes of equal height, current background, per-box pages (FR-008),
  `Part::Box`; tests with the numbers of research R6
- [ ] T007 [US1] `src/wayland/workspaces.rs`: bind the manager when the IPC is configured, feed the
  model, activate

## Phase 3: US3 Never lose a window (P1)

- [X] T008 [US3] `src/ipc/client.rs`: non-blocking connect, subscribe, one request at a time, reply
  timeout, backoff (research R5, data-model.md `IPC state`); `tests/ipc.rs` against a fake socket:
  requests, events, coalescing, bad magic, oversize, truncation, timeout, refusal, disconnect,
  reconnect, no socket
- [ ] T009 [US3] `src/wayland/app.rs`, `toplevels.rs`, `src/lib.rs`: drive the client, stamps, reads
  on new handles and workspace changes, flat fallback

## Phase 4: US2 Mouse (P1)

- [ ] T010 [US2] `src/wayland/app.rs`: box click, switch before acting in another box (FR-005)
- [ ] T011 [US2] `tests/workspaces.rs`: the binary with fake compositor and fake IPC: placement,
  clicks in every box, sticky, held-back windows, loss and return of the IPC, mismatch

## Phase 5: US4 More applications (P3)

- [ ] T012 [P] [US4] `src/desktop.rs`, `src/apps.rs`: match by `Exec` program (research R8); tests

## Phase 6: Verification and docs

- [ ] T013 Run quickstart.md in the rig, fix differences, record results there
- [ ] T014 `CLAUDE.md`, spec status

## Dependencies

T001, T002 first. T003 before T004; T004 before T006; T008 needs T002; T009 needs T004, T007, T008;
T010 and T011 need T009. T012 is independent.
