# Rig check: Horizontal battery

In the headless rig, a bar with `items = ["battery"]`, `icons = []`, and `fake_upower` on a
private bus: 5, 20, 50, 80 and 100 % discharging, 50 % charging, 80 % plugged in; bar 24, 32, 42
and 72 thick, on the left and at the bottom; scales 1, 1.25, 1.5 and 2. One full screenshot each.

Done on 2026-12-26:

- Upright, with `orientation` unset before the change and `"vertical"` after: all 224 screenshots
  equal to the pixel.
- Horizontal: case, cap and filling sharp, level and signs as described. In a bar 24 thick the
  signs are a few pixels, as upright.
- A bottom bar at scale 1.5 is blurred by one row in the screenshots, upright too: the compositor
  places it on half a pixel.

Not tried: a real screen, and a real battery.
