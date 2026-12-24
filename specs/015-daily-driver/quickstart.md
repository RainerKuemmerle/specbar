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
