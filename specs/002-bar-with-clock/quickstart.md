# Quickstart: verifying M1

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo build
scripts/headless-labwc.sh <script>    # never run specbar on the live session
```

Checks in the headless rig, with results recorded below:

1. Screenshot with defaults; compare the clock box with tint2.
2. Screenshots at scale 1, 1.25, 1.5 and 2, zoomed in.
3. Maximize a window; it must start at x = 42.
4. Two outputs; remove one, remove all, add again.
5. Pointer: hover, press, release inside and outside; command runs once, no zombie.
6. Minute change updates the clock; idle wakeups over several minutes.
7. Time zone change through a substitute zone file (`SPECBAR_ZONE_FILE`).
8. Bad configuration and unknown argument.

## Results

Run on 2026-12-23 against headless labwc.

| Check | Result |
|---|---|
| 1. Against tint2 17.0.1 | clock box 42 x 30 at the bottom; date row differs by at most 11/255 per channel, time row only in the digits that had changed |
| 2. Scales 1, 1.25, 1.5, 2 | borders solid (1, 1, 2, 2 px), text on whole pixels. At 1.5 on a 1280x800 mode the output is 533.3 logical pixels high and `grim` returns 799 rows with the bottom one resampled; an exact mode (1281x801) is sharp all round |
| 3. Maximized GTK 3 window | starts at x = 42 |
| 4. Hotplug: 2 outputs, one removed, back, all off, back | one bar per output in each step, process kept running |
| 5. Pointer | pressed background while held; one run per click; none when pressed or released off the clock, or with the right button; no zombies; arrow cursor. A command still running when the bar stops goes on in its own process group |
| 6. Idle, release build | 1 thread; no wakeup in 15 s within a minute; 6 in 3 minutes (timer and buffer release each minute); the new minute on screen 58 ms after the boundary; RSS 7.7 MB (1.2 MB anonymous) |
| 7. Zone file UTC, then Tokyo (rename), then New York (`ln -sfn`) | shown time and date follow within 0.5 s |
| 8. Bad configuration, unknown argument | automated in `tests/config.rs` and `tests/exit.rs` |
| Custom file: width 60, panel background, two clocks, 2 px border, hover colour, unknown font | as configured; the unknown family is reported and monospace used |

Not verified: suspend and setting the clock (this machine's clock is not touched; the unit test
covers an alarm whose time has passed, and cancel-on-set is the kernel's `TFD_TIMER_CANCEL_ON_SET`
behaviour); a real `zwlr_layer_surface_v1.closed` from labwc (only the hand-played compositor in
`tests/surfaces.rs`); the cursor fallback for compositors without cursor-shape; a real monitor.
