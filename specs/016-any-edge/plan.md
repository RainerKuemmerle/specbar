# Implementation Plan: Any edge

**Feature**: `016-any-edge` | **Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md)

## Technical context

Rust, the existing crates; **no new dependency**. Affected: `config.rs`, `layout.rs`, `scene.rs`,
`wayland/{bar,popup,app}.rs`, `wayland/app/{tooltips,menu,calendar,tray}.rs`.

## Design

- **Edge** (`config::Edge`) and thickness are fields of each `Bar`, taken from `panel` when the bar
  is made. Layout and popup placement take the edge from the bar, never from the configuration, so
  M10 can give monitors different ones by changing only what `Bar::new` is given.
- **One layout, two axes.** `layout.rs` does its geometry in a frame where `y` runs along the bar
  and `x` across it, and turns every rectangle into screen coordinates as it is emitted
  (`Axis::turn`, which swaps x and y for a horizontal bar and is the identity otherwise). The left
  bar therefore goes through the same numbers as before. Only text has a direction: battery,
  volume and clock measure their length from text widths in a horizontal bar.
- **Text widths** depend on the scale, so `draw_bars` measures them per horizontal bar
  (`Advances`); vertical bars measure nothing.
- **Popups**: `popup::beside` and the positioner take the edge. The height a menu may have is the
  bar's for vertical bars (as before) and the output's less the thickness for horizontal ones; the
  output's height comes from `wl_output.mode` and `.geometry` (transform) and the bar's scale.
- **Clock**: `clock.horizontal_lines`, beside `clock.lines`; the timer steps by the set in use.

## Constitution check

I: no new timer, source or redraw; measuring happens only when a horizontal bar is redrawn.
II: output mode and transform are bounded before use. III: only layer-shell and xdg-shell
positioners. IV: tests for all four edges in the same change. No deviation.
