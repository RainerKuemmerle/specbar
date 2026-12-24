# Checks

`cargo test` covers the config errors, the boxes' layout and hover, and, with the running bar
against the fake compositor (`tests/buttons.rs`), left, middle, right and wheel on a button in a
box and in the launcher. `tests/docs.rs` covers the guide's keys, defaults and examples.

## In the rig (2026-12-24)

Stub commands only (`true`); no real program was run. Buttons with
glyphs (U+EB94 in the launcher, U+F027C in a box of its own), a theme icon and an
SVG file in one box: scales 1 and 1.5, hover, pressed and tooltip as launcher icons. The glyphs
are centred; waybar's 20 pt became the default.
