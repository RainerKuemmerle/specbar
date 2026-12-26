# Implementation Plan: Built-in themes as files

**Feature**: `034-themes-as-files` | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)

## Technical Context

Rust, no new crate: `build.rs` embeds the files, `toml` reads them.

## Constitution Check

- Lean: the files are in the program; only those of the chosen theme are parsed. Pass.
- Robust: a user's file is bounded as before; a chain of bases ends. Pass.
- Upstream-friendly: nothing compositor-specific. Pass.
- Tests ship with the change. Pass.

## Design

- `build.rs`: `themes/*.toml` becomes `BUILT_IN: &[(name, text)]`, `default` first.
- `theme.rs`: the reader of theme files moves here from `config.rs`, one for both kinds. A
  built-in theme is its file over its base, followed at most as deep as there are files.
- `config.rs`: finds the user's file, bounds it and puts the line into messages.

## Decisions

- **Mocha is the base** of the other flavours: it is a whole theme, so no file is only a part that
  shows up in the list of themes.
- **Without `base` a built-in file starts from `default`**, as a user's does: a copy of it is then
  the same theme.
- **Parsed on each use**, no cache: a few short files, a few times at start and reload.
