# Manual verification: Launcher

All in `scripts/headless-labwc.sh` with stub desktop files; never the real applications.

1. **Geometry**: run specbar and tint2 with the same three entries (copies whose `Exec` is a stub),
   compare screenshots pixel by pixel.
2. **Pointer**: hover and hold on an icon with `vpointer`; screenshot.
3. **Start**: click; the stub records arguments, environment, parent and process group; `ps` shows
   no zombie.
4. **Focus**: the stub runs `examples/activate`, which loses focus and takes it back with its token;
   without a token it stays unfocused.
5. **Scales**: 1.25 and 2; screenshots.
6. **Memory**: `VmRSS` of the bar before and after this feature.

## Results

Run on 2026-12-23 against headless labwc, with stub desktop entries.

| Check | Result |
|---|---|
| 1. Against tint2 17.0.1 | box 42 x 86 and icons at x 9, y 6/31/56 in both; icons look the same (scaling and SVG antialiasing differ by up to 32/255 on single pixels); brightness of hover and pressed pixels equal |
| 1. Difference left | see below |
| 2. Hover, pressed | backgrounds and brightness as tint2; released outside starts nothing |
| 3. Start (click at x = 1) | `"a b"` stays one argument, `%U`/`%f`/`-- %F` leave nothing; `Path` is the working directory; own process group, parent specbar; no zombie after the programs ended; a program outlives the bar; missing program: diagnostic; `Terminal=true`: the configured terminal gets `-e program args` |
| 4. Focus | after another window took the focus, the stub got it back with its token; a control with a bogus token did not. No answer and no protocol: `tests/launch.rs` |
| 5. Scales 1, 1.25, 1.5, 2 | icons rendered at 24, 30, 36 and 48 px, sharp |
| 6. Memory, release build | RSS 7.6 MB before, 9.0 MB after (anonymous 1.2 to 1.3 MB, the rest is code); binary 6.1 to 7.8 MB |
| Real default entries | the three icons are shown; none was started |

Difference left to tint2: its border rounding code computes a negative corner radius, which widens
the fill of every box by 0.6 px under the left, right and bottom borders. On the faint hover and
pressed backgrounds of an icon, those borders look brighter than in specbar. Not imitated; to be
accepted or changed in M8.

Not verified: real applications (never started, by design); a real monitor. If a program is not
on labwc's `PATH`, its icon is shown and a click reports that it cannot run it.
