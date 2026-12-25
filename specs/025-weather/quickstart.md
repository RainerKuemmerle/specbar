# Checks: Weather

1. `cargo test --test weather` (made-up `curl`, no network).
2. In the headless rig, with made-up `HOME` and `XDG_*` and a made-up `curl` first in `PATH`: a
   bar with `script:weather`, vertical and horizontal, default, Frappé and Latte; hover for the
   tooltip; stale and no-weather states.

## Results

2026-12-25:

- `cargo test --test weather`: 16 tests pass.
- `scripts/screenshots.sh`: `docs/images/weather.png` as expected; the other images differed only
  in time and date and were left.
- Rig with made-up `HOME`, `XDG_*`, made-up `curl` and a dead `https_proxy`: seven weather items
  (day, night, storm, old, no network, no coordinates, Unicode symbols) on a left and a bottom bar
  in the default theme, Frappé and Latte. Symbols, dimming and tooltips as expected; nothing on
  the bar's standard error. Unicode symbols come from whatever font has them and vary in size.
- Not done: the script from a bar against the real service, a real network loss or suspend,
  `shellcheck` (not installed). `dash -n` and `bash --posix -n` are clean.
- fmt, clippy and six full test runs pass, three of them with three test binaries at once.
