# Implementation Plan: Bar with a Clock

**Branch**: `main` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

Layer-shell surfaces on every output, painted with tiny-skia from a small scene description; a TOML
configuration with named backgrounds; a module layout with shared hit testing; a clock driven by a
real-time timer. Decisions in [research.md](./research.md), configuration format in
[contracts/config.md](./contracts/config.md).

## Technical Context

**Language/Version**: stable Rust, edition 2024, `rust-version = "1.89"`
**Testing**: `cargo test` without compositor or bus; headless labwc for behaviour ([quickstart.md](./quickstart.md))
**Target**: Linux, Wayland
**Constraints**: one thread, no blocking calls, no `unsafe`, no wakeups beyond the minute

New dependencies:

| Crate | Why, and why std or an existing one does not suffice |
|---|---|
| `wayland-protocols`, `wayland-protocols-wlr` | Layer shell, viewporter, fractional scale, cursor shape |
| `wayland-cursor` | Cursor theme on compositors without cursor-shape |
| `tiny-skia` | Antialiased fills into a premultiplied pixel buffer (M2 adds scaled icons) |
| `cosmic-text` | Font lookup by family, shaping, fallback and rasterizing |
| `jiff` | Time zones and strftime formats |
| `rustix` | timerfd, inotify, memfd without `unsafe` |
| `toml`, `serde` | Configuration parsing with positions in errors |

## Constitution Check

| Principle | Verdict |
|---|---|
| I. Lean and Event-Driven | Pass. One timer per minute, only while a bar exists; redraw only on a changed scene; no frame callbacks; no polling |
| II. Robust IPC | Pass. Sizes and scales from the compositor are clamped; lost connection exits with a diagnostic |
| III. Upstream-Friendly | Pass. Core, wlr-layer-shell and staging protocols; optional ones have fallbacks |
| IV. Tests Ship With the Change | Pass. Config, styles, layout, hit testing, pointer, clock, zone watch, spawning and painting have unit tests |
| Constraints | Pass. Stable Rust, no `unsafe` |

Re-checked after design: unchanged.

## Design

```text
config  ──> modules (layout) ──> Scene ──> paint (tiny-skia + text) ──> shm buffer ──> surface
pointer ──> hit test on the laid out items ──> hover/pressed state, click actions
timer / inotify / SIGCHLD ──> app ──> redraw bars whose scene changed
```

- `config.rs`: file format, defaults, validation. `style.rs`: colours and backgrounds.
- `layout.rs`: panel items along the bar; fixed and filling lengths. Each module returns its length,
  draws into the scene and registers clickable items (`ItemId { module, index }`), which M2, M3, M6
  and M7 reuse.
- `pointer.rs`: pure hover/press/click state machine.
- `scene.rs`: list of boxes and texts in logical pixels, comparable, so that "nothing changed" is an
  equality test. `paint.rs`, `text.rs`: rasterize at a scale.
- `clock.rs`: formatting, zone file, next minute. `timer.rs`: timerfd and inotify.
- `spawn.rs`: detached commands and reaping (M2 reuses it).
- `wayland/`: `app.rs` (globals, outputs, events), `bar.rs` (surface, scale, drawing), `shm.rs`.
- `event_loop.rs`: unchanged role; it now also polls the application's other event sources between
  Wayland reads.

Startup: parse arguments, load the configuration (fail before connecting), set up signals, connect,
send `get_registry` and `sync`. When the sync returns, check the required globals and create bars.
No roundtrips.

## Project Structure

```text
src/{main,lib,error,event_loop,config,style,layout,pointer,scene,paint,text,clock,timer,spawn}.rs
src/wayland/{mod,app,bar,shm}.rs
examples/vpointer.rs      virtual pointer for the headless rig
tests/surfaces.rs         missing globals and closed surfaces
examples/config.toml      the built-in defaults, written out
tests/config.rs           bad files are reported; the example equals the defaults
```

## Complexity Tracking

No violations.
