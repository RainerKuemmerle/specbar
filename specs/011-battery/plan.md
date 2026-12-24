# Implementation Plan: Battery

**Branch**: on `main` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md) |
**Research**: [research.md](research.md)

**Language**: Rust 2024. **No new dependency**: zbus, as the tray.

## Constitution Check

- **I**: signals only; a re-read needs a signal about a property that is shown, at most one per
  100 ms. No timer otherwise. The bar is redrawn only if its scene differs.
- **II**: at most 16 devices; every value checked; a lost bus or UPower hides the module and is
  waited for (NameOwnerChanged, or backoff for the bus itself).
- **III**: UPower is the desktop standard; nothing labwc specific.
- **IV**: units for the model and the events, `tests/battery.rs` against a private bus with a fake
  UPower, including misbehaviour and disappearance.

## Design

```text
src/battery/mod.rs      Device, Snapshot, Reading (several combined), glyph and tooltip,
                        Alerts (when the commands run): all pure
src/battery/upower.rs   one future: connect, watch, read everything, publish a Snapshot
src/wayland/app/battery.rs   what the bars show; runs the commands, once, for all bars
src/layout.rs, config.rs     Item::Battery, [battery]
tests/common/upower.rs       fake UPower, also examples/fake_upower.rs for the rig
```

- After any relevant signal everything is read again (`OnBattery`, `EnumerateDevices`, `GetAll`
  per device), in one job next to the message stream. No incremental state that can drift.
- Calls go to UPower's unique name, so they cannot start it. It is asked to start once per run.
- `scripts/headless-labwc.sh` points `DBUS_SYSTEM_BUS_ADDRESS` at nothing, and so does the test
  harness, so that no test or rig run reads the real system bus.
