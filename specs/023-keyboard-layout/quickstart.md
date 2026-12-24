# Checking the keyboard layout

`scripts/headless-labwc.sh` with `LABWC_BIN` set to the fork's labwc, `XKB_DEFAULT_LAYOUT=eu,de`,
`XKB_DEFAULT_OPTIONS=grp:shift_caps_toggle`. A headless compositor has no physical keyboard: run a
second labwc in it with `WLR_BACKENDS=wayland`, and the bar in that one. Then:

1. The bar shows `EU`; hover: tooltip `EurKEY (US)`.
2. `vkeyboard` types Shift+Caps Lock into the outer compositor: `DE`.
3. Click: `EU`. Wheel down and up: the next and the previous.
4. `XKB_DEFAULT_LAYOUT=us` in the config directory's `environment`, `kill -HUP` the rig's labwc:
   the item goes; with `us,de` it comes back.
5. The same bar against the old fork and plain labwc: no item, windows and boxes as before.

## Results


2026-12-24, fork `rainer/ipc-keyboard-layout`, all in throwaway rigs.

- Step 1: `EU`, tooltip `EurKEY (US)`; a command changed it to `DE` within 100 ms (screenshot).
- Step 2 does not work as written: keys that reach a nested labwc carry no XKB state change, so
  `grp:` options do not act. The key path was run instead in the headless rig with a build of
  the fork patched (not committed) to have a keyboard fed from a FIFO: no item without a
  keyboard, shown when one is plugged in, Shift+Caps Lock switches, and a click on the second of
  two outputs switches both bars. `names = { de = "Ger" }` showed `Ger`.
- Step 3: click and one wheel notch switched. Flooding is covered by tests.
- Step 4: one layout hid the item, four showed `US`, `eu,de` came back.
- Step 5: the old fork (`a9bbdff8`): no item, one message. `/usr/bin/labwc` has an earlier IPC
  with inputs and no events (research.md): no item, the same message.
- Seen on all four edges at scale 1.5, and in the default, Latte and Frappé themes.
- The sanitizer build of the fork ran the bar script: no report.
- Default panel (workspace boxes, new and old fork) against a build of `8ece993`: 0 differing
  pixels.
- Idle wakeups in 15 s: 0 with the item and 0 without. A letter and a Shift woke the bar twice
  with and without it.
- Not tried: a real keyboard, the live session, per-window layouts and virtual keyboards with
  the bar watching (both checked at the IPC only).
