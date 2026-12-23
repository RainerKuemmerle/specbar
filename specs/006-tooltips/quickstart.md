# Quickstart: check M5

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo build --examples && cargo build
```

In the rig (`scripts/headless-labwc.sh`), with stub launcher entries and
`examples/toplevels`:

1. Hover launcher, tasks, `+N`, clock, empty space; compare with tint2 (CLAUDE.md).
2. Titles: long, multi-line, control characters, Hebrew, Arabic, CJK, emoji, markup.
3. Change a title and close a window under the pointer; click; wheel.
4. Scale 1.5; two outputs, unplug the one with the tooltip.
5. Wakeups before, with the clock's tooltip and after; RSS before and after in a release build.

## Results

2026-12-23, `/usr/bin/labwc` (and the fork's for item 7), headless, screenshots looked at.

1. Launcher, tasks, clock, `+N`: shown beside the bar; none on a free box. With tint2 and the same
   texts: clock identical `(42,773) 126x24`, launcher line at `(42,6)`, two lines `53x40` identical,
   mixed scripts `218x24` (tint2 `216x28`), long title `538x72` (tint2 `549x72`).
2. Newlines break; BEL, ESC and a right-to-left override are gone; markup is literal; Hebrew is
   right aligned and ordered; CJK, emoji (colour, joined), Thai, Devanagari, hieroglyphs shown;
   3000 characters without a space wrap; cut titles end in `…`; `+N` lists one title per line.
3. A new title replaces the text while open; closing the window shows the one that slid under the
   pointer; a click and the wheel hide it, the next motion shows it again.
4. Scale 1.5 sharp. Two outputs: each tooltip on its own output. Output with the bar unplugged and
   plugged again: bar alive, tooltips work.
5. Release build, wakeups in 10 s: idle 0; task tooltip open 0; clock tooltip open 15 (tick and
   buffer release each second); after closing 1 (the minute). RSS 9.6 MB before M5 and 9.8 MB
   after at start; 10.1 MB after a Latin tooltip; 34 MB after rare scripts (research R6).
6. Bottom of the bar: the clock's and a 16-line `+N` tooltip stay on screen.
7. Fork's labwc, workspace boxes: task and `+N` tooltips in the second box.

Not tried: the live session, a real GPU, touch.
