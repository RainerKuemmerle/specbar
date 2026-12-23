# Quickstart: verifying the skeleton

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo build
scripts/headless-labwc.sh <script>    # never run specbar on the live session
```

Manual checks in the headless compositor:

1. Start `target/debug/specbar &`, wait a second, read `voluntary_ctxt_switches` of every
   `/proc/$pid/task/*/status`, wait 10 s, read again: unchanged, and there is one task.
2. `kill -TERM $pid` and, in a second run, `kill -INT $pid`: status 0, no output.
3. In a third run, stop the compositor you started (its PID is `$LABWC_PID`): status 1 and the
   "lost the Wayland connection" line.
4. Without a compositor (`env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET`): status 1 and the "cannot
   connect" line.

## Results

Run on 2026-12-23 against headless labwc (debug build). All passed.

| Check | Result |
|---|---|
| 1. Idle 10 s | one task; 2 voluntary and 2 involuntary context switches both before and after |
| 2. SIGTERM, SIGINT | status 0, no output |
| 3. labwc killed by PID | status 1 after 14 ms: `specbar: lost the Wayland connection: Io error: Broken pipe (os error 32)` |
| 4. No display, and a wrong `WAYLAND_DISPLAY` | status 1: `specbar: cannot connect to the Wayland compositor: Could not find wayland compositor` |

In check 3 the rig itself exits with 124, because its compositor is gone.

Not verified: CI on GitHub (no remote; the YAML parses), building with exactly Rust 1.89, D-Bus
against a bus daemon (the test uses a peer-to-peer pair), and a signal in the first milliseconds of
startup.
