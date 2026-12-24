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

