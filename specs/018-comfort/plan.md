# Implementation Plan: Comfort

**Feature**: `018-comfort` | **Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md)

## Technical context

Rust, **no new dependency**; `rustix` gains the `process` feature (signalling the child and the
parent-death signal). New: `src/watch.rs` (paths to inotify, settling), `src/supervise.rs`,
`src/wayland/app/reload.rs`, `debian/`. Changed: `config.rs` (`[[monitor]]`), `main.rs`,
`lib.rs`, `wayland/{app,bar,toplevels,workspaces}.rs` and the `app/` modules that read
`panel.items`.

## Design

- `watch::Files` takes a list of paths (M11 adds theme files) and is one more source on the loop.
  It tells that something may have changed; the reload reads and compares.
- `lib::run` gets the path to load from; `reload.rs` applies.
- Each bar remembers which section it follows; items are looked up by bar, as `ItemId.module`
  is an index into that bar's items. `layout` is given the bar's `Panel`.
- A bar is made once its output has said its name, if there are sections at all; without any,
  nothing changes.
- The clock's step is the least over the lines of the edges that show it.

## Constitution check

I: inotify only, a timer only after an event; the supervisor sleeps in the loop and is woken only
by signals. II: the file is bounded as before; a broken one changes nothing. III: nothing
compositor-specific. IV: unit tests for watch, sections and restart policy; tests against the fake
compositor for reload, sections and supervision. No deviation.
