# Implementation Plan: Volume panel

**Branch**: on `main` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md) |
**Research**: [research.md](research.md)

**Language**: Rust 2024. **No new dependency.**

## Constitution Check

- **I**: events only, no polling. Subscriptions and queries follow what is shown: the default
  output for the item (as now), sources and recording streams for `microphone-in-use`, device
  lists only while the panel is open; closing it subscribes to less again. No new timer while
  closed. While open, the key repeat timer only while an arrow is held.
- **II**: lists are bounded (64 devices, 128 streams), names and descriptions cut and cleaned,
  frames at most 1 MiB (a list holds every device with its properties), every value checked; a
  malformed reply drops the connection, never the bar.
- **III**: the PulseAudio protocol; nothing labwc specific.
- **IV**: units for parsing, pending changes and layout; `tests/volume.rs` for client and bar
  against the fake server, `tests/volume_panel.rs` for the popup. Drawing and real servers by
  hand, recorded in [quickstart.md](quickstart.md).

No violations.

## Design

```text
src/volume/protocol.rs  requests and the four lists, by the version negotiated
src/volume/mod.rs       Device, Kind, percentages; State: the server's word with what was asked on
                        top, per device; default choice; one write in flight
src/volume/client.rs    what is wanted (output, recording, panel) sets the subscription mask and
                        the queries of a cycle
src/volume/view.rs      the panel: size, scene, hit areas by device identity; no Wayland
src/wayland/app/volume.rs        items, click, wheel
src/wayland/app/volume_panel.rs  the grab popup: pointer, drag, wheel, keys
config.rs, layout.rs, symbols.rs item `microphone-in-use`, new keys, microphone symbol
tests/common/pulse.rs   sources, streams, defaults, moves
```

- A cycle of queries is sent at once and taken over only when all of it has been answered, so
  that a list and the default's name never disagree for the drawing. Events during a cycle only
  mark another.
- Hit areas name devices by the server's index, which is not used again. A click counts only if
  press and release meet the same target; a drag ends when its device goes or the default moves
  on.
- A choice of device is shown at once: `SET_DEFAULT_*`, then the streams are listed and those
  of programs moved.
- The panel's size changes with the lists: the popup is repositioned (`xdg_popup` 3), or
  closed where the compositor cannot.
- Looks: the background, padding, font and colours of `[menu]`, two new colours in `[volume]`
  for the slider, both from the palette.
