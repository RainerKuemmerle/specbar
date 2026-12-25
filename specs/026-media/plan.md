# Implementation Plan: Media

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-25 | See [research.md](research.md),
[data-model.md](data-model.md), [quickstart.md](quickstart.md).

## Design

- `src/media/mod.rs`: players, which one is shown, texts and what a click or wheel asks. `Media`
  is the handle the bar polls, as `tray::Tray`. No Wayland or drawing.
- `src/media/bus.rs`: one future on the session bus. Each read and call is a job beside the
  message stream, with a time limit; one read per player at a time, the next at least 100 ms
  later. It yields after 64 messages in a row, so that a flood cannot keep the loop.
- `src/wayland/app/media.rs`: the item's face per bar, click, wheel and the gesture's time.
- `src/layout.rs`: what draws a script item (a picture and lines of text) becomes a function of
  a face and its style, used by both; `ScriptMark` gets a drawn `Symbol` for a font without the
  glyph (`symbols.rs`: play and pause).
- `src/config.rs`: `Item::Media` named `media`, table `[media]`: `background`, `padding`,
  `font`, `glyph_font`, `color`, `paused_color`, `playing_icon`, `paused_icon`, `max_length`,
  `exclude`, `tooltip`. Colours are the roles `text` and `subtext`.
- Reload: the client is made anew when the item appears or goes or `exclude` changes.
- Docs: `docs/configuration.md`, `docs/troubleshooting.md`, README; a made-up player
  (`examples/fake_player.rs`, from `tests/common/mpris.rs`) for tests, rig and screenshot.

## Constitution check

Lean: signals only; no timer (the pauses between reads run only after a signal); no new crate.
Untrusted input: FR-010, with tests of malformed values, floods, a hung player and a lost bus.
Upstream: MPRIS is the standard interface; off by default. Pass.
