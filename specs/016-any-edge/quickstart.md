# Quickstart: Any edge

`cargo test` covers layout and hit areas on all four edges, and anchors and popup positions
through the fake compositor. By eye, in the headless rig (`scripts/headless-labwc.sh`):

1. Start with `position` set to each edge in turn; scales 1 and 1.5.
2. Maximize a window: it keeps clear of the bar.
3. Hover launcher, task, tray and clock; open a tray menu with its submenu; open the calendar.
4. Repeat popups at 640x480.
5. Left bar: compare with the build before the feature, pixel by pixel.

## Results

Rig with the fork's labwc, 2026-12-24. Scripts were temporary; `scripts/screenshots.sh` repeats
the horizontal picture.

- **Left bar, old build against new**: neutral defaults and `examples/tint2.toml`, scales 1 and
  1.5, frozen clock text; idle, tooltips at launcher, task, tray and clock, tray menu, calendar,
  and a box with more windows than fit. 32 images, **0 differing pixels** (two runs of the old
  build also agree with each other).
- **Right, top, bottom**: the same states, seen at scales 1 and 1.5: popups open away from the
  bar, submenus open to the left where the edge or screen leaves no room, the calendar slides
  onto the screen.
- **Reserved space**: with each edge, a window moved against it (`MoveToEdge`) stops at the bar.
- **Small outputs** (640x480, 360x640), each edge: calendar and menu on screen.
- **Thickness** 24, 42, 64 with two clock lines, volume percentage and drawn symbols: fine at 42
  and 64; at 24 the two lines only just fit. At 64 launcher and tray take two rows, and task
  icons stay at `task_padding` from the top.
- Not tried: a real monitor, a rotated output, touch.
