# Implementation Plan: Translations

**Feature**: `031-translations` | **Spec**: [spec.md](spec.md) | **Date**: 2026-12-25

## Summary

`translations/*.toml`, compiled in by a build script, read at start by `src/i18n.rs`. A `Words`
value is chosen from the configuration and the environment, held by `App`, and passed to whatever
writes text. Scripts get their words in environment variables.

## Technical Context

Rust, no new crate: `toml` (already a dependency) reads the files; plural rules and placeholder
filling are a few lines of our own (fluent or gettext would add dependencies, and gettext needs
files installed and locales generated). `pure-rust-locales` gives the day and month names.
Tests: unit tests, `tests/translations.rs` for the files, the script tests, the headless rig.

## Constitution Check

- Lean: no timer, no wakeup; two small files parsed at start and on reload; no dependency. Pass.
- Robust: the files are compiled in; an entry that is wrong is left out and shows in English.
  Script output is read as before. Pass.
- Upstream-friendly: nothing compositor-specific. Pass.
- Tests ship with the change: yes. Pass.

## Design

- **Files**: [contracts/translation-file.md](contracts/translation-file.md). Stable keys, named
  placeholders, `en.toml` with `where` for each.
- **Keys in Rust**: an enum `Key` in `i18n.rs`, so that a mistyped key does not compile; a test
  holds the enum and `en.toml` to each other. Translators never touch it.
- **`build.rs`**: lists `translations/`, writes `include_str!` lines into `OUT_DIR`. Nothing is
  installed, so the Debian package needs no change.
- **Checking** is one function, used at run time (a bad entry is dropped) and by the tests (it is
  reported).
- **Plural rules**: a file names one of `one_other`, `french`, `polish`, `east_slavic`, `czech`,
  `none`, so that most further languages need no code.
- **Choice** (FR-006, FR-007): `Words::choose(language, environment)` gives the words, the locale
  for `.desktop` keys and the locale for names. `App` calls it at start and in `apply`, which
  already rebuilds the launcher; it also drops the application menu's list and the script runners
  whose environment changed.
- **Names** (FR-009): `clock.locale`/`calendar.locale`; else, in a bar that is not English or
  whose `language` is set, those of the session or of the language; else as before.
- **Categories** are sorted by their translated name, "Other" last; in English that is today's
  order.
- **Scripts**: [contracts/script-environment.md](contracts/script-environment.md). The words are
  in the same files (keys `script_…`), so translators have one place and the checks and the
  review table cover them. The environment is part of a script's `Spec`, so a change of language
  restarts it. The weather answers from its cache, so this asks the service nothing new.
- Plurals in scripts: the bar hands over a table (one letter for each number) instead of the
  scripts knowing rules.
- **Review tables**: `scripts/translations.py` (Python's `tomllib`, development only).
- **Tests pinned**: unit tests pass `Words::english()` or an explicit environment; the harness
  clears the environment already and now sets `LANG=C.UTF-8`; the rig script does too.

## Project Structure

```
build.rs                    new
translations/*.toml         new, 8 files
src/i18n.rs                 new
src/{appmenu,battery,brightness…,volume}   take &Words
src/script/mod.rs           Spec.env
examples/scripts/*.sh       words from the environment
scripts/translations.py     new
tests/translations.rs       new
docs/translating.md         new
```
