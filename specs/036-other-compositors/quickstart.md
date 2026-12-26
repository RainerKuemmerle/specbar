# Quickstart: Other compositors

`cargo build --examples`, then `scripts/other-compositors.sh sway|niri|wayfire|labwc SCRIPT`.
In SCRIPT start the bar, `toplevels`, `tray_item`, `fake_pulse`, a made-up backlight and stub
desktop entries, drive them with `vpointer` and `vkeyboard`, and take pictures with `grim`.

## Checked on 2026-12-26

In all four unless said:

- Bar on all four edges, a maximized or tiled window gets the rest; calendar from each.
- Scales 1 and 1.5 with calendar and application menu.
- Taskbar: click, middle click; minimize, restore and wheel (labwc, Wayfire).
- Workspaces: cells and click (sway, niri, labwc), wheel (sway, niri).
- Tray menu and submenu, application menu and submenu by keys, calendar keys and copying,
  volume panel with keys, script panel, Escape in each.
- Tooltips, keep-awake's inhibitor, on-screen display of volume and brightness.
- Two outputs: a bar on each, popup and keyboard on the second, outputs off and on, with a
  popup open (sway, Wayfire, labwc).
- The compositor ends: `lost the Wayland connection`, status 1.
- Who has the keyboard after each way of closing.

Not tried: real hardware, a real session, niri's outputs off and on (its one output is a window),
idle daemons, Hyprland, river.
