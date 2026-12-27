# Implementation Plan: Rounded corners

**Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md)

- `src/style.rs`: `Background::radius` and `corner_room`, the padding that the curve needs.
- `src/config/`: `radius` in `FileBackground`, docs row, schema.
- `src/scene.rs`: `Op::Box` has a `radius`.
- `src/corners.rs` (new): coverage of one corner, one blend for border and fill, and the cutting of
  contents. `src/paint.rs` uses it; with radius 0 the code path is that of before.
- Popups (`menu.rs`, `tooltip.rs`, `calendar/view.rs`, `volume/view.rs`, `script/view.rs`): padding
  raised to `corner_room`.
- `layout.rs`: the sign moves in.

## Constitution check

I: no timer, no new dependency, redraws as before. II, III: no IPC or protocol. IV: tests for the
painting, the configuration, the layout rules and reload. Pictures and timings are recorded in
research.md.
