# Implementation Plan: Translations for scripts of one's own

**Feature**: `033-script-translations` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Technical Context

Rust, no new crate: `toml` reads the files, `file::read` bounds them, `watch::Files` watches.

## Constitution Check

- Lean: no timer, no polling; an inotify instance only when there is something to watch. Pass.
- Robust: untrusted files and commands, bounded and checked; nothing is run to find a path;
  nothing fatal. Pass.
- Upstream-friendly: nothing compositor-specific. Pass.
- Tests ship with the change. Pass.

## Design

- `i18n.rs`: `Words` keeps the candidate languages in order (FR-004), of which the bar takes the
  first that specbar has. `Words::for_script(find)` takes the first that specbar has or `find`
  has a file for. The bar's `script_` words and their handing over go.
- `script/translations.rs` (new, no Wayland): the script file of a command (FR-001), the folder
  (FR-002), what to watch, reading with its problems.
- `config.rs`: `Script::translations: Option<String>`, not in `Spec`: the runner compares what the
  script is told, so it restarts exactly when that changes.
- `wayland/app/script_words.rs` (new): the environment of each script with a folder, the watch
  (set before reading) and what was reported. Loaded at start, in `apply`, and on the watch.
- `examples/scripts/translations/*.toml`: the `script_` entries of `translations/*.toml`, moved
  without the prefix. `tests/translations.rs` and `scripts/translations.py` cover both sets.

## Decisions

- **All configured scripts are read**, shown or not: simpler, and a mistake is told at once.
- **Watch of its own**, not the configuration's: that one only acts when the configuration differs.
- **`SPECBAR_LANG` follows the words** (contract). Alternative: a second variable and `LANG` kept
  at the bar's; then a Czech script would be told `en` with Czech words. Rejected.
- **A broken file does not count** for the choice of language: the next candidate is taken.
- **Any shell operator gives up**, also `x.sh 2>/dev/null`: the rule stays easy to say, and the
  key is there.
- **One file for all scripts of a folder**, so the bounds are per file: the examples have 70
  entries of 256, under 4 KiB of 32.
- **No new example script** (the roadmap asked for one): the seven show the mechanism.
