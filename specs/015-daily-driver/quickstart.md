# Checks by hand

All in the headless rig; the results are recorded below.

## Defaults and the example (2026-12-24)

1. Old binary and old defaults (with the example's calendar settings) against the new binary with
   `examples/tint2.toml` cut down to `LTSBC` and no start button, same windows, same minute, one
   rig session: bar, launcher tooltip and calendar differ in **0 pixels**.
2. Defaults in an empty HOME, battery and volume stepped through 72 %, 8 %, charging, plugged and
   full, and 20, 50, 90 %, muted, bluetooth: every state is a distinct drawn symbol.
3. Found on the way: Symbola, installed system-wide, maps U+F008E to a picture of its own. For
   private-use characters only the configured font and icon fonts count now.

## Beside tint2 (2026-12-24)

`scripts/compare-tint2.sh`, plus one-off runs with idle, hover, pressed and tooltip states and
with the battery. Numbers in [docs/from-tint2.md](../../docs/from-tint2.md). No specbar fault
found. Two rig artefacts: tint2 needs two pointer motions to show hover, and lists its own
launcher tooltip as a window under Xwayland.

## Long running (2026-12-24)

One bar with `examples/tint2.toml` (commands stubbed), made-up UPower and sound server, its own
session bus and a relay in front of the IPC socket, driven by a script in a rig. RSS,
descriptors, threads and children read from `/proc` after each step; pictures looked at.

| Phase | Result |
|---|---|
| 25 reconfigurations, 1 to 8 workspaces | boxes follow; 21 to 22 descriptors |
| 2 outputs; launcher, task, tray and volume tooltips, calendar, menu; unplug own and other output; none; 30 replugs | popups go with their output; 18 (none) to 24 descriptors, 21 at the end |
| 9 modes and scales, mode change under an open calendar | drawn right; on 640x360 the boxes are slivers |
| 5 rounds of all peers gone and back in random order, each flapped 8 times | all modules return within the 30 s backoff; 21 descriptors. Test tray items register once, so they must start after the bar reconnected; real ones register again |
| 600 windows, then 7 minutes of random input | see [performance](../../docs/performance.md#over-time) |
| specbar beside waybar, then waybar quits | specbar sits beside it, then at the edge; tray icon in place |

No fault in the bar was found in these phases.

## Measurements

[docs/performance.md](../../docs/performance.md). Wakeups: `voluntary_ctxt_switches`; CPU:
`schedstat`; memory read with no second instance of the same binary, which would share PSS.
