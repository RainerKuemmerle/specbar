# Implementation Plan: More example scripts

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-25 | See [research.md](research.md),
[quickstart.md](quickstart.md).

## Design

- `examples/scripts/notifications.sh`: no interval; `gdbus monitor` piped into a loop that tracks
  whether the name is owned and prints one JSON line when what it shows differs or not.
  Clicks are the table's `command`, `right_command` and `middle_command`, calling `dunstctl`.
- `examples/scripts/disk.sh`: an interval of 300 s. Hidden by printing an empty object: an item
  without text, glyph or icon takes no room, so the script sends its glyph itself.
- `examples/scripts/updates.sh`: an interval of 3600 s, a time limit of 60 s.
- `tests/example_scripts.rs`: each script with made-up `gdbus`, `dunstctl`, `df` and `apt-get`
  first in `PATH`.
- Docs: a section in `docs/configuration.md`, `docs/troubleshooting.md`, README, screenshot.

## Constitution check

Lean: notifications by events; disk space and updates have no event worth a watcher, so they are
run at intervals, named here as polling. No change to the bar, no new crates. Pass.
