# Tasks: Project Skeleton

**Input**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md),
[contracts/cli.md](./contracts/cli.md), [quickstart.md](./quickstart.md)

Tests are requested: the constitution requires them.

## Phase 1: Setup

- [X] T001 Create `Cargo.toml` (edition 2024, rust-version 1.89, MIT; dependencies as in plan.md),
  `src/lib.rs`, `src/main.rs`; generate and commit `Cargo.lock`

## Phase 2: Foundational

- [X] T002 `src/error.rs`: `Error::{Setup, Connect, Lost}` with the messages of contracts/cli.md
- [X] T003 `tests/common/mod.rs`: fake compositor on a Unix socket; start the binary against it with
  a clean environment; wait with a deadline and collect status and standard error

## Phase 3: US1 - run and stop (P1)

**Independent test**: `cargo test --test exit --test idle`

- [X] T004 [US1] `tests/exit.rs`: SIGTERM and SIGINT give status 0 within 1 s and no output; an argument gives
  status 2
- [X] T005 [P] [US1] `tests/idle.rs`: one thread, and no context switches while idle
- [X] T006 [US1] `src/event_loop.rs`, `src/lib.rs`, `src/main.rs`: signals, connect, registry, loop,
  exit status

## Phase 4: US2 - explain a lost bar (P1)

**Independent test**: `cargo test --test exit`

- [X] T007 [US2] `tests/exit.rs`: no compositor, refused socket, compositor closing, protocol error:
  status 1 and the diagnostic, within 1 s
- [X] T008 [US2] `src/event_loop.rs`: map read, flush and dispatch failures to `Error::Lost`

## Phase 5: D-Bus on the loop (FR-005)

- [X] T009 [US1] `tests/dbus_on_loop.rs`: zbus peer-to-peer pair beside `run`: method call and
  signal, handler on the main thread, a timer on the same loop, no new thread

## Phase 6: US3 - trust a change (P2)

- [X] T010 [P] [US3] `.github/workflows/ci.yml`: fmt, clippy, test; validate the YAML locally
- [X] T011 [P] [US3] `CLAUDE.md`: commands, headless rig, module layout

## Phase 7: Polish

- [X] T012 Run the three checks on a clean checkout
- [ ] T013 Run the manual checks of quickstart.md in headless labwc and record the results there

## Dependencies

T001 → T002, T003 → US1 → US2 → T009 → US3 → Polish. T004 and T005 are independent of each other,
as are T010 and T011.
