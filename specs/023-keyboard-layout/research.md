# Research

Checked against sway c7aa14ea (2026-12-20) and wlroots 0.20.1 sources, and sway-ipc(7).

## Sway's protocol (`sway/ipc-server.c`, `ipc-json.c`, `commands/input/xkb_switch_layout.c`)

- Message types: `RUN_COMMAND` 0, `GET_INPUTS` 100; event `input` 0x80000015 with `change` one of
  `added`, `removed`, `xkb_keymap`, `xkb_layout`, `libinput_config`, and `input` as in `GET_INPUTS`.
- A keyboard has `identifier` (`vendor:product:name`, spaces and unprintable characters as `_`),
  `name`, `type` `"keyboard"`, `xkb_layout_names` (may contain null), `xkb_active_layout_index`,
  `xkb_active_layout_name`, plus `repeat_delay`, `repeat_rate`, `vendor`, `product`, `libinput`.
- `RUN_COMMAND` answers an array, one object per command: `{"success":true}`, or `success` false
  with `parse_error` and `error`. `xkb_switch_layout` takes one argument: `next`, `prev` (both wrap)
  or a number; "Invalid argument.", "Invalid layout index." (negative); a number past the last
  layout succeeds and does nothing. Command names ignore case, the rest does not.
- A new keyboard gets `xkb_keymap` as well as `added`; a keymap change sends `xkb_keymap` only.

## Compositor design

- Every change ends in the modifiers of a member of labwc's keyboard group (keys, `layoutScope`
  through `keyboard_update_layout`) or in a new keymap (`--reconfigure`). Virtual keyboards are not
  in the group.
- wlroots syncs the members one by one, so one switch is several signals. Decision: each hook only
  schedules an idle callback that compares the first physical keyboard's keymap and layout with what
  was last reported: one event per actual change, and nothing for other modifiers.
- Rig: with `WLR_BACKENDS=wayland` a second labwc runs as a window of the headless one and gets its
  seat's keyboard as a physical keyboard (`backend/wayland/seat.c`). The unmodified binary's key
  path is exercised with `examples/vkeyboard` typing into the outer compositor.

## Short names

- `xkb_layout_names` are descriptions ("German", "EurKEY (US)"). libxkbcommon does not map them
  back. Decision: read the XKB registry (`evdev.xml` and `evdev.extras.xml`, where `eu` is) and map
  description to layout name; a variant maps to its layout. Capitals: `DE`, `EU`, `US`.
  `shortDescription` is not used: it is `en` for `us`.
- Directories, first hit wins: `$XDG_CONFIG_HOME/xkb/rules`, `$XKB_CONFIG_ROOT/rules` or
  `/usr/share/X11/xkb/rules`.
- Parser: `roxmltree`, already in the tree through `resvg`, so no new code to build.
- Unknown name: its first two letters or digits, in capitals.

## Found in the rig: a labwc with inputs but no events

The installed `/usr/bin/labwc` accepts `subscribe ["input"]` and answers `GET_INPUTS`, but has
no `input` events and no switch command (it has the strings of the fork's IPC before
`a9bbdff8`). The item would have shown a stale name. Decision: probe with a switch that changes
nothing, see [contracts/ipc.md](contracts/ipc.md).
