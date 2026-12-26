# Research: Other compositors

sway 1.12, niri 26.04, Wayfire 0.10.1 and labwc 0.20.3 (the fork), headless, 2026-12-26. Who has
the keyboard was read from `examples/toplevels` and the bar's `WAYLAND_DEBUG`.

## The fault

sway and niri give a popup's grab no `wl_keyboard.enter` while the bar's layer surface asks for
none. labwc and Wayfire do.

## What was tried

| Request | When | sway | niri |
|---|---|---|---|
| `on_demand` | before the grab, or after | no keyboard | keyboard only if after the grab |
| `exclusive` | before the grab, same batch | works | no keyboard |
| `exclusive` | after the grab | no keyboard | works |
| `exclusive` | on the popup's configure | keyboard once, then `popup_done` | works |
| `exclusive` | before, the grab a `wl_display.sync` later | works | works |

**Decision**: `exclusive`, then a sync, then the grab.

- `on_demand` gives sway nothing: it moves the keyboard to such a surface only when it is
  clicked, and the click was before the request.
- niri installs the keyboard grab of a popup at once and moves the keyboard later, when it
  refreshes; the grab then holds it where it was. After a sync it has refreshed.
- Layer shell before version 4 has a boolean whose yes is the same value, so there is one path.

**labwc and Wayfire**: asked the same. The order of focused and activated windows over opening
and closing every popup, by key, click on the bar, on the desktop and on another window, was the
same as with the request left out. So no compositor is detected.

## Seen, not specbar's to change

- sway: after a click on the empty desktop closes a popup, no window has the keyboard, with or
  without the request; with it, `wl_keyboard.leave` comes only with the next focus. A new window,
  a click on a window or a switch of workspace take it.
- sway: if the window that had the keyboard closes while a popup is open, closing the popup
  leaves no window focused; without the request another window would have had it at once.
- labwc: an exclusive layer surface keeps other windows from taking the keyboard. So does a
  popup's grab, and a new window, a request to activate one, the window switcher's keys and a
  close while a popup was open ended with the same focus as with the request left out.
- niri: after a client destroys its grabbing popup itself, the first pointer motion is lost.
  Nothing with a mouse; a rig has to move twice.
- Wayfire: without a background program, old pictures of a moved bar stay on the empty desktop.
  With `swaybg` they do not.
