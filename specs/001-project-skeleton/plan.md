# Implementation Plan: Project Skeleton

**Branch**: `main` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

A library plus a thin binary. The process runs one `zruntime::block_on` on its only thread. That
loop waits for the Wayland socket and for signals, and it is also the runtime that zbus uses by
default, so later D-Bus traffic is served on the same thread with no helper and no adapter.
Library choices and alternatives are in [research.md](./research.md).

## Technical Context

**Language/Version**: stable Rust, edition 2024, `rust-version = "1.89"` (zbus)
**Primary Dependencies (added in M0)**:

| Crate | Why, and why std or an existing one does not suffice |
|---|---|
| `wayland-client` 0.31 | The Wayland protocol. Pure Rust backend: no system `-dev` package |
| `wayland-backend` 0.3 (`log`) | Already a dependency of wayland-client; the feature stops it printing a second diagnostic line. No logger is installed |
| `zruntime` 0.2 (`helper`, `signal`) | std has no readiness waiting, timers or signals. It is the runtime zbus 6 already runs on |
| `zbus` 6.8 (dev only, `p2p`) | Proves D-Bus on the loop. Becomes a normal dependency in M6 or M7 |

**Testing**: `cargo test`. No compositor or bus: a fake server on a Unix socket, and zbus
peer-to-peer over a socket pair.
**Target Platform**: Linux, Wayland
**Project Type**: desktop application (single crate: `lib` + `bin`)
**Constraints**: zero wakeups when idle; no polling anywhere in M0
**Storage**: none

## Constitution Check

| Principle | Verdict |
|---|---|
| I. Lean and Event-Driven | Pass. Readiness and signals only; no timers in M0; one thread; dependencies justified above |
| II. Robust IPC | Pass. Wayland loss and protocol errors exit with a diagnostic. No other IPC yet |
| III. Upstream-Friendly | Pass. Core protocol only |
| IV. Tests Ship With the Change | Pass. Exit paths, idleness and D-Bus integration are automated |
| Constraints | Pass. Stable Rust, `Cargo.lock` committed, no `unsafe`, MIT-compatible dependencies |

Re-checked after design: unchanged.

## Design

### Loop (`src/event_loop.rs`)

`run(connection, signals)` is an `async fn`. Each turn:

1. Dispatch queued Wayland events, then flush.
2. `prepare_read`; if events are already queued, start over.
3. Await the first of: signal (return `Ok`), socket readable (read, `WouldBlock` is harmless),
   socket writable (only while a flush is blocked).
4. A read, flush or dispatch error returns `Error::Lost`, carrying the protocol error if there is one.

The socket is registered once, as a duplicate descriptor. Signal handlers are installed before
connecting, so a signal during startup is kept. No blocking roundtrip is made at startup, so a
compositor that never answers cannot make the process ignore SIGTERM.

Later milestones add event sources as further branches of step 3, or as tasks on the same runtime
that report through a channel. A wall clock that survives suspend needs a `CLOCK_REALTIME` timerfd
(M1), not `zruntime::sleep`, which is monotonic.

### D-Bus on the loop

zbus 6 runs a connection on the zruntime runtime of the thread that builds it. Building it inside
our `block_on` therefore puts its socket and tasks on our loop. `tests/dbus_on_loop.rs` proves this
with a peer-to-peer pair running next to `run`: method call and signal arrive, the handler runs on
the main thread, and the process gains no thread.

The condition to keep: build connections inside the `block_on`, never outside it or on another
runtime, or zruntime starts a helper thread.

### Errors and exit status

See [contracts/cli.md](./contracts/cli.md).

## Project Structure

```text
specs/001-project-skeleton/  spec.md plan.md research.md quickstart.md contracts/cli.md tasks.md
Cargo.toml  Cargo.lock
src/main.rs          arguments, block_on, exit status
src/lib.rs           startup: signals, connect, run
src/error.rs         Error and its diagnostics
src/event_loop.rs    the loop
tests/common/mod.rs  fake compositor, running the binary
tests/exit.rs        missing, lost, protocol error, signals, arguments
tests/idle.rs        no wakeups when idle
tests/dbus_on_loop.rs
.github/workflows/ci.yml
CLAUDE.md
```

No data model: the feature holds no data.

## Complexity Tracking

No violations.
