# Checking translations

1. `cargo test` (files, choice, plurals, scripts).
2. `scripts/translations.py de` and `scripts/translations.py all`: the review tables.
3. In the rig (`scripts/headless-labwc.sh`): `LANG=de_DE.UTF-8 specbar`, or `language = "de"`;
   open each popup and hover each item.

## Results

Headless rig with the fork's labwc, made-up UPower (two batteries), sound server, weather and
commands, 2026-12-25. Pictures were looked at.

- German, French and Polish on a left and a bottom bar at scale 1 and 1.5: app menu with a
  submenu and a search without a match, volume panel, the tooltips of battery (discharging,
  charging), volume, microphone, brightness, keep-awake, workspace, failed script and the
  example scripts, and the forecast panel. Nothing was cut off or overlapped; popups grow with
  their text. Missed: the failed script's tooltip on the Polish bottom bar at scale 1 (the pointer
  hit the clock; seen there at 1.5). The calendar has no words of its own beyond the locale's.
- Spanish, Italian, Portuguese, Dutch: menu, volume panel and battery tooltip, both bars at
  scale 1; menu and panel on the left bar at 1.5.
- Not opened: the keyboard layout's tooltip (the layout's name, from outside) and tray menus
  (the application's words; their search uses the same header as the application menu).
- Found and fixed: French had no space before the colon of a coming day in the weather tooltip.
- English, old binary with old scripts against new with new, clock text fixed: 40 pictures at
  scale 1 and 40 at 1.5 (both bars, every surface above and the calendar), all identical.
- Release build, old against new in the rig, 30 starts each: 76-78 ms to the first buffer before,
  70-77 ms after (noise). RSS of the bar after 8 s: 16628 kB before, 16724 kB English, 16760 kB
  German; binary 9133448 to 9291576 bytes. Wakeups in 60 s: 4 to 9 in every case.
- The Debian package was not built (it writes outside the repository). Its source is the whole
  tree, so `build.rs` and `translations/` are in it, and its install list did not need a change.
- `cargo fmt --check` and clippy clean; `cargo test` three times and the 37 test binaries three times
  with three at once: 527 passed, 0 failed each time.
