# Research: Rounded corners

## Drawing

A rounded box is its straight parts, filled as before, and four corner squares of the radius. In
a corner square each pixel has a coverage of the outer curve and of the inner one (radius minus
border width, same centre; below 0 a square corner). The pixel is blended once, with
`fill × inner + border × (outer − inner)`, premultiplied: a see-through border over a see-through
fill has no seam, and a fully covered pixel is exactly that of a straight box. As before, a pixel is
border or fill, never one over the other.

Coverage is the distance of the pixel's centre from the curve (`radius + 0.5 − distance`, clamped),
worked out for one corner and mirrored, so that the four are the same. The radius is whole physical
pixels, at most half the shorter side.

**Not tiny-skia's paths**: an outer and an inner path are two blends or an even-odd path with its
own rounding of the straight edges, which must not change.

## Contents

The scene has no tree. Painting keeps a stack of rounded boxes: an op that lies within the box on
top is its content; any other op closes that box. On closing, the pixels of the four corner squares
are taken back to what the box itself left there, in proportion to what the inner curve does not
cover. Boxes in boxes work by the order of closing. This is one place for every module; the other
way, padding rules in each layout, would have to be right for every item, popup and configuration.

- An op on exactly the box's rectangle is on it, not in it: an icon keeps its corners over its own
  cell, and the calendar's hover keeps its border over today's mark.
- A box with nothing to see cuts nothing.
- The first box of a surface is closed last; the sign for a mistake is drawn after all are closed,
  moved in by what the bar's corner needs.

Cutting a popup's text would be worse than the corner, so popups also raise their padding
(`Background::corner_room`). The first row of a menu at radius 30 would lose its first letter
without it. Up to radius 8 the default padding is enough, and nothing moves. The bar's items are
not changed: their size along the bar is the user's padding.

The calendar's grid is drawn on the labels' boxes, not in them, so its outer lines showed square
corners behind the curves. With round labels only the lines between cells are drawn
(`calendar::view::between`); with square ones the grid is as before.

A corner's pixels are copied and taken back only if something is drawn into one: most boxes hold
their content in the middle.

## Surfaces

All surfaces have ARGB8888 buffers, no opaque region is set anywhere, and every redraw paints a new
transparent image and damages all of it. So the corners are see-through and nothing of an older
frame stays. Input regions are not changed: a click in a popup's corner counts for the popup.

## Looked at and measured (2026-12-27)

**Without a radius**: screenshots of the build from before and of this one, in the headless labwc:
all four edges at scales 1, 1.25, 1.5 and 2, each with the bar, a hovered item, the sign, a
tooltip, a tray menu, the application menu, the month, the year, the volume panel and the
on-screen display (11 pictures, 176 in all). All equal to the pixel.

**With a radius**: screenshots with radius 1, 4, 8 and 30, borders 0, 1 and 3, dark, light and
see-through colours, on all edges and scales (not every combination). The bar's and popups'
corners also in sway 1.12, niri 26.04 and Wayfire 0.10.1.

**Time**, CPU time of the bar's process, release builds in turn, the best of 3 to 8 runs on a
machine that was busy with other work (runs differ by about 10 %):

| | before | now, no radius | radius 8 |
|---|---|---|---|
| 500 redraws of a full bar | 0.49 and 0.56 s | 0.50 and 0.58 s | 0.65 s (against 0.58) |
| about 500 redraws of a menu, highlight moving | 0.21 s | 0.21 s | 0.24 s |
| about 200 redraws of the year, pointer moving | 1.23 s | 1.28 s | 1.29 s |

So a full bar costs up to about 0.15 ms more for each redraw with round corners. The year's
medians without a radius are both 1.36 s. **Memory** is the same within its noise (16.2 MB RSS, 13 MB
PSS in all three); the release binary grew by 15 KB (9.75 to 9.77 MB).
