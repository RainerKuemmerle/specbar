# Manual check

`cargo test` covers the rule for the script file, the folders, broken and odd files, the choice
of language, the guide's example and a running bar (`tests/language.rs`).

## Headless rig, 2026-12-25

`scripts/headless-labwc.sh` with `LABWC_CONFIG` holding an empty `menu.xml`, a made-up `HOME`, a
bar along the top with `memory.sh` and `disk.sh` copied with their `translations` folder, and the
guide's `downloads.sh` with its `de.toml` in a folder of its own; tooltips by hovering,
pictures with `grim`.

| Step | Seen |
|---|---|
| `LANG=de_DE.UTF-8` | "Arbeitsspeicher 3,6 von 15,3 GiB", "/: 90 % belegt, 47,0 GiB frei", "2 Dateien in Downloads" |
| `de.toml` edited while the bar runs | "2 Dateien warten" |
| `de.toml` made `[text` | "2 files in Downloads"; one line `specbar: translations: …/de.toml: not TOML: line 1: …` |
| `LANG=C.UTF-8` | "Memory 3.5 of 15.3 GiB", "/: 90 % used, 47.0 GiB free", "2 files in Downloads"; nothing on standard error |

The Debian package was built later the same day with `scripts/release.py 0.1.0 --dry-run`, with a
debhelper unpacked but not installed: `examples/translations/` is in it beside the scripts, and
nothing in `examples/` is compressed.

Not checked: a real link of a dotfiles manager.
