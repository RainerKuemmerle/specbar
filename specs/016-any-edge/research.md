# Research: Any edge

## The old `width`
**Decision**: a silent alias of `size`; both at once is an error. **Why**: existing files keep
loading and the meaning (the thickness of a left bar) is the same. Rejected: an error naming
`size` (breaks working files for a rename).

## A second set of clock lines
**Decision**: `clock.horizontal_lines`. **Why**: one setting per orientation lets monitors with
different edges share a configuration (M10), and `clock.lines` keeps its meaning. Rejected:
joining `lines` into one row (fonts and zones per line make the result odd) and a `rows` switch.

## Where popups may go
labwc constrains a layer surface's popups to the whole output, not to the area beside the bar
(`src/layers.c`, `handle_popup_commit`). So direction comes from anchor and gravity, and a submenu
of a bottom bar must itself not reach below its menu: its anchor rectangle ends where its bottom
should be, and it grows upwards from there.

## Sizes that follow the bar (optional in the roadmap)
**Decision**: not done. **Why**: it would have to scale `icon_size`, `task_size`,
`task_min_size`, paddings and about eight fonts, and say what an explicit value then means. That
is not simple. Icons already shrink to fit a thinner bar, and a thicker one gets more rows of
icons or larger ones by setting `icon_size`, `task_size` and the fonts.

## Text in a horizontal bar
Battery and volume icons take a square slot as wide as their line is high (or the glyph, if
wider), so that the level changing does not move anything; the volume's number reserves the width
of `100%`. Text items get 4 px of room at each end besides their padding, which alone (1 px, made
for centred text in a wide bar) is too tight.
