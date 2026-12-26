# Research: Horizontal battery

## Size

Height three quarters of the icon's line, width twice that. At 42 that is 36 by 18 pixels, which
is about the inside of a vertical bar's box; the upright battery is about as high as the line.
Deriving the height from the line keeps `battery.font` in charge of the size; a narrow bar limits
it to half the room.

## Filling

Rounded to whole pixels, so that the edge of the level is sharp. The upright battery blends its
last row, and keeps doing so (FR-002).

## Keeping the upright pixels

`symbols.rs` has a test with a hash of the upright battery in all states at sides 1 to 96,
recorded before the change.
