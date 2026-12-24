# Implementation Plan: Daily driver

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-24

## Approach

- **Fonts** (`src/text.rs`): `monospace`, `sans-serif` and `serif` are asked for as generic
  families. Each is bound to the first installed of a short list, else to any face of that kind,
  so that it resolves where DejaVu is missing. `Text::covers(text, font)` says whether shaping
  finds a glyph for every character.
- **Symbols**: a new `src/symbols.rs` draws battery and speaker with `tiny-skia` paths into a
  square. The faces of battery and volume carry what they mean (level, state); layout emits the
  glyph if it is covered, else the symbol.
- **Defaults** (`src/config.rs`): generic fonts, no launcher entries, ISO date for the clipboard.
- **Example**: `examples/tint2.toml`, parsed by a test.
- **Robustness**: rig scripts first; a fix only for what they show, each with a test under plain
  `cargo test` against the fake compositor or peers.
- **Measurements**: release build in the rig, `/proc` counters. Results in `docs/performance.md`.
- **Release profile**: measured, then `lto`, `codegen-units = 1`, `strip`. `panic` stays `unwind`:
  icon decoding relies on catching a panic.

No new dependency. No data model or contract changes: the configuration keys are unchanged.

## Constitution check

Lean: symbols add no I/O, timer or dependency. Robust IPC and upstream: unchanged. Tests ship with
the change. No deviations.
