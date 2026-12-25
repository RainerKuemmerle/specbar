# Implementation Plan: Translations for scripts of one's own

**Feature**: `033-script-translations` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Technical Context

Rust, no new crate: `toml` reads the files, `file::read` bounds them, `watch::Files` watches.

## Constitution Check

- Lean: no timer, no polling; an inotify instance only if a script has `translations`. Pass.
- Robust: untrusted files, bounded and checked; nothing fatal. Pass.
- Upstream-friendly: nothing compositor-specific. Pass.
- Tests ship with the change. Pass.

## Design

- `i18n.rs`: `Words` keeps the candidate languages in order (FR-003), of which the bar takes the
  first that specbar has. `Words::for_script(find)` takes the first that specbar has or `find` has
  a file for, and builds the environment. The reading of a `[text]` entry is shared with the bar's
  files; without an English original it takes any placeholders.
- `script/translations.rs` (new, no Wayland): reads a directory for `Words`, returns the
  environment and the problems.
- `config.rs`: `Script::translations: Option<String>`, not in `Spec`: the runner compares what the
  script is told, so it restarts exactly when that changes.
- `wayland/app/script_words.rs` (new): the environment of each script with translations, the
  watch on `DIR/CODE.toml` of each candidate language (set before reading), and what was reported.
  Loaded at start, in `apply`, and on the watch; `sync_scripts` takes it from there.

## Decisions

- **All configured scripts are read**, shown or not: simpler, and a mistake is told at once.
- **Watch of its own**, not the configuration's: that one only acts when the configuration differs.
- **`SPECBAR_LANG` follows the words** (contract). Alternative: a second variable and `LANG` kept
  at the bar's; then a Czech script would be told `en` with Czech words and English days. Rejected.
- **A broken file does not count** for the choice of language: the next candidate is taken.
- **Example**: `backup.sh`, how long ago a backup ran, by the time of a file that the backup
  touches. Useful, offline, needs only coreutils `stat` and `date`, and counts days and hours.

## Structure

`src/i18n.rs`, `src/script/translations.rs`, `src/wayland/app/script_words.rs`, `src/watch.rs`
(a name for the message), `src/config.rs`; `examples/scripts/backup.sh`,
`examples/scripts/backup-translations/de.toml`; `debian/specbar.examples`; `tests/`.
