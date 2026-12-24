# Checking the battery

`cargo test` covers the model, the configuration, the layout, the host against a private bus with
a made-up UPower (changes, nonsense, hanging, leaving and returning, the bus going) and the
commands of a running bar with two outputs.

In the rig: a private `dbus-daemon`, `examples/fake_upower.rs` on it, recording stubs for the
commands (never the real `notify-send`), `scripts/headless-labwc.sh`.

## Results (2026-12-24)

| Check | Result |
|---|---|
| Levels 100, 90, 89, 55, 11, 10, 6, 5, 0 % discharging | Glyph follows the level; green down to 11, orange at 10 and 6, red at 5 and 0 |
| Charging, plugged | Bolt and plug glyphs, green |
| Tooltip held open | "Battery 57% / Discharging, 2 h 5 min left", updated to 56 % and to "Charging, 45 min until full"; gone with UPower |
| UPower leaves and returns; only a mouse battery | Battery and its space disappear and come back |
| Two batteries | One icon |
| Two outputs | Same icon on both; each command recorded once per event |
| Scale 1.5 | Glyph sharp |
| Beside waybar, full battery | Same glyph; showed that waybar's "green" is #008000, not #00ff00, now the default |
| Release build, two idle minutes | 4 wakeups with the battery, 4 without (the clock); five signals about an unused property: 5 wakeups |
| Release build, memory | RSS 10.8 MB with the battery, 10.6 MB without; 1.3 MB anonymous; 1 thread |

The comparison with waybar covers the full battery only: waybar reads the machine's own battery.

## Not checked

Against the real UPower (read once with `upower -d` for the property values), on a real
discharge, charge or unplugging, over a suspend, and with a real notification daemon.
