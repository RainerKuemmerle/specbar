# Quickstart: Any edge

`cargo test` covers layout and hit areas on all four edges, and anchors and popup positions
through the fake compositor. By eye, in the headless rig (`scripts/headless-labwc.sh`):

1. Start with `position` set to each edge in turn; scales 1 and 1.5.
2. Maximize a window: it keeps clear of the bar.
3. Hover launcher, task, tray and clock; open a tray menu with its submenu; open the calendar.
4. Repeat popups at 640x480.
5. Left bar: compare with the build before the feature, pixel by pixel.

## Results
