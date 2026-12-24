# Checks: Calendar

The results of 2026-12-24 are below.

1. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
2. Rig, scales 1 and 1.5: open, flip months, hover, title, Escape, clicks outside and on the
   clock; screenshots judged; next to the reference program's picture with its settings.
3. Rig, two outputs: opens on the clicked bar; unplugging that output closes it.
4. Rig: `wl-paste` (headless only) after clicking a day.
5. Release build: memory and idle wakeups, closed and open.

## Results (2026-12-24)

Rig: `headless-labwc.sh`, the fork's labwc, pixman, virtual pointer and keyboard, outputs of
1280x800. No real hardware, monitor, suspend or clipboard manager.

- **Scale 1**, `clock.locale = "de_DE"`, `weekdays = "single"`: opens above the clock, stays on
  the screen; hover, next month, title back to today, day copied (title shows `15.12.2026`, the
  cell is framed). Closes on Escape, on a click on the empty desktop and on the clock.
- `wl-paste` returned the date with the calendar open and after closing it, listed the five text
  types, and `wl-paste --watch` (as `cliphist` is run) received it.
- **Scale 1.5, two outputs**: opens on the output whose clock was clicked; unplugging that output
  closed it, the bar went on and opened it on the other. Grid lines and digits are sharp; the
  horizontal lines were wider than the vertical ones at first, fixed.
- **Next to the reference program** (its build, run in the rig with a home and `TMPDIR` of its own and a copy
  of its configuration): same month, days, week numbers 49 to 1, single-letter Monday-first
  weekdays, weekend columns, neighbouring days dimmed, the 24th marked. Differences: specbar's
  colours, `‹ ›` for the arrows, no month menu or year field in the header.
- Two further clocks (`%b %-d %H:%M:%S`), ticking.

## Cost (release build, `taskbar` and `clock`)

| | before M7.6 | after |
|---|---|---|
| Binary | 11.96 MB | 12.71 MB |
| VmRSS idle (anonymous) | 9384 kB (1392) | 10440 kB (1532) |
| Wakeups in 60 s, calendar closed | 2 | 2 |
| Calendar open | | 10700 kB, 2 wakeups in 60 s |
| Closed again | | 10700 kB, 2 wakeups in 60 s |

The idle megabyte is mostly the locale data's pointers, which the loader relocates at start
(`.rela.dyn` +217 kB, `.data.rel.ro` +133 kB, `.rodata` +58 kB) and code (+234 kB). Linking
with `-z pack-relative-relocs` or a packed table of names would win much of it back; not done.
