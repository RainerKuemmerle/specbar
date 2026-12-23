# Implementation Plan: Launcher

**Branch**: `main` | **Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md)

## Summary

A `launcher` panel item. Desktop entries are read once at startup; icons come from a new icon module
that M3, M6 and M7 reuse; a click requests an `xdg-activation` token and then starts the command
through `spawn::Children`.

## Technical Context

Rust (stable), one thread on `zruntime`, `wayland-client`. New direct dependencies:

| Crate | Why | Cost |
|---|---|---|
| `resvg` 0.51, no default features | SVG icons; renders with our `tiny-skia`. No text, fonts, raster images or svgz | pure Rust; usvg, roxmltree, kurbo and friends |
| `png` 0.18 | PNG icons with a size check before decoding | already needed by resvg's `tiny-skia` |

Theme lookup and desktop-entry parsing are our own code (research R1, R2).

## Constitution Check

| Principle | Check |
|---|---|
| I Lean | No polling; icons are read when first drawn, then cached (bounded). One one-shot timer per pending launch. Dependencies above. |
| II Robust IPC | Files are bounded and tolerant; the token string is checked before use. |
| III Upstream | `xdg-activation-v1` is a standard protocol and optional. |
| IV Tests | Parsing, lookup, decoding, colour adjustment, layout and launch are unit tested; activation and the look are checked in the rig. |

Deviation: icons are decoded on the loop thread. They are few small local files, read once per size
and cached, so a worker thread is not worth its cost. No violation after design.

## Structure

```text
src/asb.rs              tint2's alpha/saturation/brightness on straight RGBA
src/desktop.rs          desktop entries: parse, localize, Exec tokenising and field codes
src/icons/mod.rs        Icons: cache, render at a pixel size, fallback image
src/icons/theme.rs      Icon Theme lookup
src/icons/decode.rs     bounded PNG and SVG decoding, scaling
src/launcher.rs         the configured entries and the command each one starts
src/wayland/activation.rs  token requests and pending launches
examples/activate.rs    test client that activates its window with a given token
```

Changed: `config.rs` (`[launcher]`, icon keys), `scene.rs`/`paint.rs` (`Op::Icon`), `layout.rs`
(launcher geometry; a target may be wider than what is drawn), `wayland/app.rs` (wiring only).
