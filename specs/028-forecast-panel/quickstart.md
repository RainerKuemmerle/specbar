# Quickstart: Forecast panel

`cargo test` covers parsing, layout, the popup protocol and the script with a made-up `curl`.

In the rig (never the real service): a `curl` stub printing a made-up answer first in `PATH`,
`[script.weather]` as in `docs/configuration.md`, `vpointer` to click the item. Check: the panel
beside each of the four edges, scales 1, 1.25, 1.5, the themes default, Frappé and Latte; a second
click, a click elsewhere and `vkeyboard esc` close it; an old record shows its age.

## Results

2026-12-25, headless rig with the fork's labwc, made-up `curl`; pictures looked at.

| Check | Result |
|---|---|
| Left, right, top, bottom bar | Panel beside the item, on the output, away from the edge |
| Scales 1.25 and 1.5 (left and bottom bar) | Sharp, columns aligned |
| Default, Frappé, Latte | Readable; hour times, low temperatures and footer are the theme's dimmed |
| Second click, click on the desktop, Escape | Closed |
| Record 45 minutes old | "Not updated for 45 minutes" in the warning colour, item dimmed |
| Long title, cells and footer, eight columns, another script | Cut with `…` or wrapped; inside the panel |
| Default fonts, `SYMBOLS=unicode` | Symbols shown |
| Wakeups in 120 s, release build | 4 with a script without panel, 4 with a closed panel, 3 after opening and closing |

Not tried: a real screen, touch, a real monitor, the real service.
