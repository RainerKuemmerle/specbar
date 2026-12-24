# Implementation Plan: Volume

**Branch**: on `main` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md) |
**Research**: [research.md](research.md)

**Language**: Rust 2024. **No new dependency**: the PulseAudio native protocol, the few messages
needed, written here.

## Constitution Check

- **I**: the server's subscription events; no polling. A timer only while a reply is awaited, and
  to reconnect (100 ms doubling to 30 s). The one repeated wakeup is that backoff while there is
  no server, which has no event to wait for that is worth a second mechanism. The bar is redrawn
  only if its scene differs.
- **II**: the server is untrusted: frames of at most 256 KiB, every length checked against what is
  there, strings bounded, at most 32 channels, one read per turn of the loop, a deadline on every
  reply. Unknown messages are ignored. A lost server hides the module and is reconnected to.
- **III**: the PulseAudio protocol is what both common sound servers speak; nothing labwc specific.
- **IV**: units for protocol and arithmetic, `tests/volume.rs` against a fake server on a private
  socket, including malformed input and disconnects. Real servers are checked in the rig
  (`quickstart.md`).

## Design

```text
src/volume/protocol.rs   frames and tagstructs: the requests, and replies and events parsed
src/volume/mod.rs        Sink, percentages, scaling with balance, the change not yet confirmed: pure
src/volume/client.rs     the socket on the loop, like ipc/client.rs: handshake, queries, writes,
                         timeout, backoff, which server (PULSE_SERVER, XDG_RUNTIME_DIR)
src/wayland/app/volume.rs  glyph, tooltip, click, wheel
src/layout.rs, config.rs   Item::Volume, [volume]
tests/common/pulse.rs      fake server, also examples/fake_pulse.rs for the rig and screenshots
```

- Queries are a cycle: server info (the default sink's name), then that sink. An event during a
  cycle only marks another one; so a storm of events costs one cycle per round trip at most.
- One write in flight. The wheel changes the wanted value, which is what is shown until a query
  sent after the last write has answered; so rapid scrolling neither floods nor jumps back.
- `scripts/headless-labwc.sh` and the test harness point `PULSE_SERVER`, `PIPEWIRE_REMOTE`,
  `PULSE_COOKIE` and the runtime directory away from the desktop's sound server.
