# Research: Taskbar

## R1: tint2 17.0.1 on a vertical panel

Read from its source (`taskbar.c`, `area.c`, `task.c`) and measured in the rig with X11 windows.

- `task_padding = x y spacing`, `taskbar_padding = x y spacing`. Along the bar: `x` of the taskbar
  before and after, its third value between tasks. So `0 0 1`: cells 1 px apart, flush to the border.
- A task is as wide as the taskbar inside its border (40 px) and `task_maximum_size` high (34).
- Icon: 34 minus the two borders = 32 px, computed once. Not centred (`task_centered = 0`): at
  border + `task_padding` x = 1 + 4 from the cell's left, so bar x 6..38; vertically centred.
- Too many tasks: `height = (inner - (n-1)*spacing) / n`, the first `remainder` cells one more.
  Icons keep 32 px and are cropped.
- A task's click area is the whole panel width.
- `toggle` only activates; `toggle_iconify` minimizes the active window, else activates.
- Hidden: `SKIP_TASKBAR`, dock-like types, and transient windows that carry any window state.

In the rig tint2 segfaults when windows appear unless the root has `_NET_NUMBER_OF_DESKTOPS` and
`_NET_CURRENT_DESKTOP` and the windows `_NET_WM_DESKTOP`, as labwc's Xwayland sets neither.

## R2: labwc 0.20

- One handle per focusable window, none for `skipTaskbar` rules; `parent` is set at map.
- `activate` unminimizes and switches workspace. Minimizing a parent minimizes its children.
- It ignores `set_rectangle`. Decision: still send it before minimizing; other compositors use it.

## R3: Icons from application ids

Decision: match, ignoring case, in this order: file name; `StartupWMClass`; last dot-separated
segment of the file name, then of the id; the id (then lower case) as a theme icon; generic icon.
Alternative rejected: reading all files at startup, which costs those who have no windows.

## R4: Overflow

Decision: shrink evenly like tint2 but scale the icon, down to 18 px cells (16 px icon), then pages.
Alternatives: tint2's unlimited shrinking (unusable, a few px per task); clipping (windows become
unreachable); a scrolling list (the wheel already acts on tasks).

## R5: Wheel and touchpad

`wl_pointer` version 8 gives `axis_value120` (120 per notch, also from high-resolution wheels);
5 to 7 give `axis_discrete`; a touchpad gives only `axis`, where 15 units make a notch, as a wheel
detent does in libinput. Accumulate per pointer; reset on stop, direction change, leave and when
another task comes under the pointer.
