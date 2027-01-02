# Other compositors

specbar is made for labwc. It was also tried in sway, niri and Wayfire, **only without a screen**:
each inside a headless labwc, with software rendering, a virtual keyboard and pointer, made-up
tray items, sound server and backlight, and screenshots. Nobody has used it there as a daily bar.

| | labwc | sway | niri | Wayfire |
|---|---|---|---|---|
| Version tried | 0.20.3 ([fork](../README.md#requirements)) | 1.12 | 26.04 | 0.10.1 |
| Bar on every edge, reserved space, scales 1 and 1.5 | yes | yes | yes | yes |
| Taskbar: focus a window, close by middle click | yes | yes | yes | yes |
| Taskbar: minimize and restore (click, wheel) | yes | no minimizing | no minimizing | yes |
| Workspace indicator, click and wheel | yes | yes | yes | not shown |
| One taskbar box per workspace, keyboard layout item | with the fork | no | no | no |
| Tooltips, menus, calendar, volume and script panels, keys in them | yes | yes | yes | yes |
| Copying a date from the calendar | yes | yes | yes | yes |
| Tray, on-screen display, reload | yes | yes | yes | yes |
| The window of the mistakes: opening, Escape, closing by a click | yes | yes | yes | yes |
| A monitor switched off and on | yes | yes | not tried | yes |

What is worth knowing:

- **sway and niri** hand a popup the keyboard only if the bar asks for it. So while a menu, the
  calendar or a panel is open, the bar's surface asks for the keyboard for itself
  (`exclusive`), and gives it back when the popup closes. The window that had it gets it again.
  After a click on the empty desktop no window has it, with or without the bar. In sway the same
  happens if the window that had the keyboard closes while a popup is open: click a window to
  go on.
- **niri 26.12** was tried with the popups only: opening and closing them and the keys in them
  work as in 26.04.
- **Keep-awake** asks for an idle inhibitor in all four; whether an idle daemon then waits was
  not tried outside labwc.
- In **Wayfire** a click on the empty desktop closes none of the popups (menus, calendar, panels,
  the window of the mistakes), and the bar keeps the keyboard. Escape, a click on a window or on
  the bar closes them.
- **Wayfire** 0.10.1 has no `ext-workspace-v1`, so there is no workspace indicator, and no
  `xdg_activation_v1`, so what the bar starts may not get the focus. Without a wallpaper
  program, parts of the bar's old picture stayed on the empty desktop after it moved to another
  edge.
- **Where a protocol is missing**, its item is empty or absent, without an error.
  `specbar --info` lists what a compositor offers.

Round corners of the bar, a menu, a tooltip, the calendar and the on-screen display were
see-through in all four.

**Not tried:** Hyprland, which needs a graphics device even without a screen; river, which needs
a window manager of its own; any other compositor. Compositors without layer shell, such as
GNOME's, cannot run specbar.

To try one in the same way: `scripts/other-compositors.sh`, whose header says how.
