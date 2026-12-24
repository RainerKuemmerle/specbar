# Checks: Palette and themes

1. `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
2. Pixel comparison: in the rig, with the screenshot script's desktop, `grim` the bar of the build
   before (commit a2d1053) and of this one, for no configuration and `examples/tint2.toml` (with
   stub commands), at scales 1 and 1.5; `magick compare -metric AE` must print 0.
3. `LABWC_BIN=... scripts/screenshots.sh`; look at every image.

## Results, 2026-12-24

2: `default` identical (0 differing pixels) for neutral defaults and `examples/tint2.toml`, scales
1 and 1.5: bar, pressed launcher, tooltip, tray menu and calendar. 3: images looked at; Latte and
Frappé tooltip, menu and indicator also checked. Not tried on a real screen.
