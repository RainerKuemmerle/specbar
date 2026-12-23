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

Not run yet.
