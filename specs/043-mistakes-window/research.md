# Research

## Where the carets go

`--check` counts terminal columns. A font of fixed width keeps to them for ASCII only: a glyph
from a fallback font (CJK, emoji, a missing one) advances by any width, and combining characters
join. So columns are not used. The line is shaped as a whole, the extent of the glyphs of the
marked bytes is taken (`Text::span`), and the carets are placed over that extent in physical
pixels (`Op::Carets`), as many as fit, spread evenly. Tabs are spaces already, from the writer of
`--check`, which also cuts long lines around the mark; a line still too wide is cut again in
pixels, keeping the mark.

## One source

`report.rs` gives the parts of a finding (place, words, line with its mark, hint) and writes
`--check`'s text from them. The window is laid out from the same parts; nothing parses that text.

## Decisions

- **Font**: `monospace`, which fontconfig resolves everywhere, at the size of `[menu]`. No key.
- **Looks**: the menu's, and the theme's `alert`. No key, no new role.
- **Footer** (count and command) only when something is not shown or is cut; a window that shows
  everything needs no command. The tooltip has it anyway.
- **Kept**: up to 100 mistakes, each string bounded; not the file's text. The count includes the
  rest. A report that stopped looking says "at least".
- **Changes**: `Source` compares the written message, which names 20 mistakes. The list is stored
  at every bad read, so a change further down updates the count; standard error is written to only
  when the message changes, as before.
- **Clicks**: a press anywhere closes the window. On its own sign that is all; on another bar's
  sign a second click opens it there. Other buttons and the wheel on the sign do nothing.

## Numbers

Release builds, headless labwc, one output.

| | before | after |
|---|---|---|
| Binary | 9.77 MB | 9.82 MB |
| First picture, median of 21 | 28.4 ms | 28.6 ms |
| RSS / PSS, idle | 15.8 / 12.5 MB | 15.8 / 12.5 MB |

RSS / PSS with the sign: 15.9 / 12.7 MB; after opening and closing the window once 16.2 / 13.0,
10 times 16.9 / 13.7, 50 times 17.6 / 14.5, 100 times the same.

Click to window drawn: 9 ms for a line of 200000 combining characters, 12 ms for a line of
900 KB, 35 ms for 60000 unknown keys. Writing the excerpt of a very long line now lets go of what
is before the part shown: with the 900 KB line the bar has 19 MB RSS, before 23.
