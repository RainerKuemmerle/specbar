# Research: M1

Library choices are in [001 research](../001-project-skeleton/research.md). This file records what
M1 settled or changed.

## No smithay-client-toolkit

**Decision**: use `wayland-client` and the protocol crates directly.

**Rationale**: every toolkit global (compositor, outputs, layer shell, shm, seat) is bound from a
`GlobalList`, which only `registry_queue_init` creates, and that call blocks on a roundtrip. The
loop must never block (a silent compositor would make the bar ignore SIGTERM; `tests/exit.rs`
covers it). What the toolkit would have saved is small here: registry handling, a buffer pool and
cursor setup. 001 planned to use the toolkit; this replaces that.

**Alternative**: a roundtrip after an asynchronous `sync`: still blocking, only less likely to hang.

## Buffers without unsafe code

Pixels are rendered into memory and written to a `memfd` with `pwrite`; a buffer is reused after
the compositor releases it. No mapping, so no `unsafe`. The extra copy is about 134 KB per redraw
at scale 1, at most once a minute.

## tint2, measured

tint2 17.0.1 runs under Xwayland in the headless rig (see CLAUDE.md). With the reference
configuration and `panel_items = C`:

- The clock box is 42 x 30 px: two 1 px borders, 1 px padding twice, and line heights of 11 and
  15 px. Pango rounds ascent and descent of a line up separately (0.83 and 0.17 em for this font):
  9 + 2 at 8 pt (10.67 px) and 12 + 3 at 10 pt. No space between the lines.
- Text colour #e7e7e7 at 80 %; the box is background 1.
- `panel_padding = h v s` is applied along the panel: in a vertical panel `h` insets the top and
  `v` the sides. A module's padding is in screen directions. specbar uses screen directions for
  both.

So specbar computes line height as `ceil(ascent) + ceil(descent)` in logical pixels.

## Text

`cosmic-text` shapes and `swash` rasterizes. Glyphs are rasterized at the physical size and placed
on integer pixels, so no resampling happens at fractional scales. Fonts are loaded on first use
from the system directories, `~/.local/share/fonts` and `~/.nix-profile/share/fonts`.

## Scale

`wp_fractional_scale_v1` with `wp_viewporter`; otherwise `wl_surface.preferred_buffer_scale`, or
`wl_output.scale`. Rectangles are laid out in logical pixels and their edges rounded to physical
pixels; borders are `max(1, round(width * scale))` physical pixels.

## Clock wake-ups

A `CLOCK_REALTIME` timerfd armed for the next minute with `TFD_TIMER_ABSTIME |
TFD_TIMER_CANCEL_ON_SET`: it fires at once after resume if the time passed during suspend, and
reports `ECANCELED` when the clock is set. An inotify watch on the directory of `/etc/localtime`
catches the file being replaced; the zone is loaded from that file (jiff caches the system zone for
5 minutes). `TZ`, if set, wins and cannot change.

## Children

SIGCHLD through zruntime's `Signals`, then `try_wait` on the children started. zruntime installs
handlers and blocks no signals, so children start with default dispositions.
