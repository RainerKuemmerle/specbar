# Research: Three months and a whole year in the calendar

## Room

Across the bar, the output's size (current mode by the bar's scale) less the bar's thickness;
along it, the bar's own length, which already leaves out other exclusive zones at its ends. A
panel of another program on a third side is not known and not subtracted.

## Order of fitting

For each of: configured weekday names, shorter ones (`long` to `short` to `single`):

1. full size with week numbers, then without them,
2. then text at 85, 75, 65 and 55 %, never below 6 pt, with the room around it shrinking faster,

each in 4, 3, 6 or 2 columns of months (three months: side by side, else on top of each other).
The first that fits is taken. Then a year falls back to three months, and these to one.

Shorter weekday names are beyond the roadmap's "without week numbers and with smaller text": at
598 x 360 (1280x720 at scale 2 beside a bar) a year does not fit with three letters in any
readable size.

## Clicks under a popup grab

labwc 0.20.3, sway 1.12, niri 26.04 and Wayfire 0.10.1, all without a screen, deliver a press on
the bar to the bar and do not dismiss the popup first. So the press of another view's button is
kept, and its release replaces the calendar; every other press closes it at once, as before.

## Cost

Release build, headless, software rendering; see quickstart.md. Without the two changes to
`paint.rs` and `text.rs` most of a year's frame was the temporary pixmap of each of some 900
boxes.
