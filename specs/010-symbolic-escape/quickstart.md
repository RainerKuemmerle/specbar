# Checks

Automated: `cargo test` (lookup, recolouring, cache; `tests/escape.rs` plays the grab by hand).

## In the headless rig, 2026-12-24

Bar with launcher entries whose icons Adwaita has only as `-symbolic`, a `tray_item icon=edit-find
menu=demo`, and an `xterm` running `cat` as the focused window. Keys by `examples/vkeyboard`
(`wlrctl keyboard type` sends keycodes that Xwayland misreads).

- Launcher and tray icons are light grey; the `success` part of `battery-level-10-charging` stays
  green. Passed.
- Typed `ab`, opened the menu, typed `cd`, Escape, typed `ef`: the window got `abef`. Passed.
- With a submenu open: Escape closed it and left the menu; a second Escape closed the menu; the
  item was told `Event 4 closed`, then `Event 0 closed`. Passed.

Not tried: a real session (the fork's or the installed labwc with a real keyboard).
