# Method

Release builds in the headless rig with a private bus, `fake_pulse`, `fake_player`, `tray_item`
and `toplevels`, all with made-up configuration.

- **Hostile SVGs:** 40 levels of `<mask>`, `<clipPath>`, `<pattern>` or `<marker>`, each using the
  one below twice, and a huge pattern (`tests/svg_helper.rs` makes the first two and the last).
  `icon=FILE` to `tray_item`, then a click on a button of the bar whose command writes the time.
- **Same pictures:** 1500 SVG icons chosen at random from `/usr/share/icons` and `pixmaps`, drawn by
  the helper and directly at 48 pixels: all equal. Slowest 25 ms.
- **Load:** `schedstat` of the bar before and after 5 s of each case, and voluntary context switches.
  The signal flood was a small zbus program that emits `NewIcon` or `PropertiesChanged` nonstop.
- **File looks:** `strace -f -e trace=file` around the bar, started by it, as attaching is not
  allowed.
- **Tests:** two full runs at the same time, `cargo test --no-fail-fast`.

Results are in [docs/performance.md](../../docs/performance.md), "Under load".
