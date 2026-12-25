# Implementation Plan: Weather

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-25 | See [research.md](research.md),
[data-model.md](data-model.md), [quickstart.md](quickstart.md).

## Design

- `examples/scripts/weather.sh` (POSIX `sh`, `curl`, `jq`, `awk`, `date`, `flock` if there is one),
  run with an `interval` of 60 s. A run prints from the cache and fetches only when due.
  Arguments: latitude and longitude. Environment: `TEMPERATURE` (`C`/`F`), `WIND`
  (`kmh`/`ms`/`mph`), `SYMBOLS` (`nerd`/`unicode`).
- All reading of the answer is in `jq`: it turns it into a checked record, which is what is
  cached, and turns the record into the line of JSON. The shell reads only curl's status and its
  own stamp file, whose number it checks to be digits.
- Script module, general:
  - `src/script/output.rs`: `glyph` in the JSON, at most 8 characters without control characters.
  - `src/wayland/app/scripts.rs`: picture order: output `icon`, output `glyph`, table `icon`,
    table glyphs.
  - `src/config.rs`: `stale` joins the built-in classes, in the palette's `dimmed`.
- Docs: a section in `docs/configuration.md`, `docs/troubleshooting.md` for the tooltips' messages,
  README, a screenshot with a made-up `curl` in `scripts/screenshots.sh`.
- Tests: `tests/weather.rs` runs the script with a made-up `curl` first in `PATH`, a made-up
  clock (`WEATHER_NOW`) and its own cache directory.

## Interface of the script module

`glyph` in a script's JSON is specbar's own, like `icon`; waybar has none, so its scripts are
unaffected. A script of anyone's that already prints class `stale` without naming it in `states`
is now dimmed; that is the one change of behaviour.

## Constitution check

Lean: nothing new in the bar but two fields. The script is run each minute because its age mark
and retries follow the clock; there is no event for either. No new crates. Untrusted input:
bounded and validated, tested with malformed answers. Upstream: standard tools, a public API,
off unless configured. Pass.
