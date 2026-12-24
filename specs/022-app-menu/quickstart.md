# Manual checks: App menu

All in the headless rig with the labwc fork, a made-up `HOME`, `XDG_DATA_HOME` and
`XDG_DATA_DIRS` with stub entries whose `Exec` writes a file, stub session commands, a stub
terminal and `notify-send`, and an `rc.xml`/`menu.xml` without a root menu. Run on 2026-12-24.

## Steps and results

| Step | Result |
|---|---|
| Click the button (launcher, left bar) | The menu opens beside the bar: search line, categories with icons, separator, the five session entries |
| Type with a virtual keyboard through the popup grab | labwc delivers it: the list is filtered; Backspace, arrows, Enter and Escape work |
| German layout: dead acute + e, ü, Shift+a, AltGr+q | é, ü, A, @. A held Backspace repeats |
| Click a category, then an application | Submenu opens; the stub starts with `XDG_ACTIVATION_TOKEN` |
| An entry with `Terminal=true` | Runs through `launcher.terminal` |
| Lock by click; End, Enter | The stubs wrote `lock` and `shutdown` |
| Enter with nothing marked or no match; press on the bar; Escape twice | Nothing starts; closes; closes |
| Add and remove an entry with the menu open, and while closed | It appears and disappears; no restart |
| Save the configuration with the menu open | The menu closes; the next one has the new width |
| 500 applications | A long category fills the height with ▲▼ and scrolls by wheel; a search lists at most 200, End, PageUp and Up keep the marked row visible |
| Left, right, top, bottom; default, Latte, Frappé; scale 1.5 (left, bottom) | Beside the bar, submenu opens away from it, theme colours |
| Two outputs; remove the one without, then the one with the menu | Stays open; closes, and the bar stays |
| Default panel, tray menu and submenu, calendar: binary of d585371 against this one | Pixel-identical but for the clock's digits |

In a debug build icons visibly appear a few at a time (about 5 s for a first opening at scale
2); in a release build they are there within the times below.

## Measurements (release build, 524 entries, scale 1)

From the button's release to the popup's first and last picture, by `WAYLAND_DEBUG` times:

| | first picture | all icons |
|---|---|---|
| Menu, first opening | 28 ms | 45 ms |
| Category with about 480 entries, first | 7 ms | 44 ms |
| Menu, later | 22 ms | 22 ms |
| Category, later | 13 ms | 13 ms |

Memory: RSS 14.6 MB before the first opening, 16.1 MB after it, and the same after later ones
(anonymous 1.7 and 2.5 MB). No context switches in 30 s after closing.

Idle default panel for 120 s: 11 context switches, as with the binary of d585371.
