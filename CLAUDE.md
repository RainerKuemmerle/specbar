# specbar

A Wayland status bar in Rust. Read `.specify/memory/constitution.md` (binding), `roadmap.md`
(maintainer's file, not committed: do not edit) and `specs/*/` before changing anything.

## Checks

All three must pass before a change is complete:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Plain `cargo test` must not need a compositor, a network or a real D-Bus bus.

## Headless rig

Never run specbar or test clients on the live Wayland session.

```sh
cargo build
scripts/headless-labwc.sh SCRIPT   # throwaway labwc and session bus; read the script's header
```

Inside SCRIPT: `wlr-randr`, `wlrctl pointer`, `grim`; `$LABWC_PID` is the headless compositor.

## Layout

- `src/main.rs`: arguments and exit status
- `src/lib.rs`: startup inside `zruntime::block_on`, signals
- `src/event_loop.rs`: the Wayland socket on the loop
- `src/error.rs`: fatal errors and their messages
- `tests/common/mod.rs`: fake compositor for running the binary
- `tests/`: exit statuses, idleness, D-Bus on the loop

## Rules of the loop

- One thread. `zruntime` is the only loop; there is no calloop, tokio or async-io.
- Create zbus connections and zruntime registrations inside the `block_on` in `lib.rs`, using
  `SharedRuntime::current()`. Elsewhere zruntime starts a helper thread.
- Never block the thread: no roundtrips or blocking I/O.
- `zruntime::sleep` is monotonic; a wall clock needs a `CLOCK_REALTIME` timerfd.
