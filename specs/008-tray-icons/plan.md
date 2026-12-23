# Implementation Plan: System tray icons and actions

**Branch**: on `main` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)

## Summary

A StatusNotifierItem host, and watcher when nobody else is, on zbus 6 running on the bar's loop.
The tray is one future polled by `App::poll`; it publishes a list of items and takes commands. The
layout gets a `tray` panel item with tint2's geometry.

## Technical Context

**Language**: stable Rust, edition 2024. **New dependency**: `zbus` 6.8 moves from
dev-dependencies to dependencies (features: the defaults minus `tracing` and `object-manager`).
D-Bus is the only way to reach tray items; nothing smaller speaks it on zruntime
(see [001 research](../001-project-skeleton/research.md)).

**Testing**: units for properties, icon choice, markup, registration strings, theme directory
search, layout; `tests/tray.rs` runs the host against a private `dbus-daemon` with fake items
(skipped with a message only where `dbus-daemon` is missing; CI has it); the rig with
`examples/tray_item.rs`.

**Constraints**: one thread; no call awaited outside the tray future; no timers while idle.

## Constitution Check

- **I**: signals only; the only timers are a call's deadline, a delayed re-read and the reconnect
  backoff. Match rules name the watcher and each item, so other bus traffic does not wake the bar.
- **II**: all properties bounded (data-model.md); bus loss degrades and reconnects with backoff;
  no session bus is not an error.
- **III**: the KDE/freedesktop StatusNotifierItem interfaces; nothing labwc specific.
- **IV**: tests with the change, including malformed data, disconnects and name takeovers.

Re-checked after design: no deviations.

## Project Structure

```text
src/tray/mod.rs        items as the bar sees them, sorting, tooltip text, commands
src/tray/props.rs      reading and bounding an item's properties
src/tray/host.rs       the connection: watcher, host, items, actions, reconnect
src/tray/watcher.rs    the org.kde.StatusNotifierWatcher interface
src/tray/themed.rs     an icon in the item's IconThemePath
src/wayland/app/tray.rs  icons, clicks and tooltips of the tray
src/layout.rs, scene.rs, paint.rs  the panel item; an image from pixels
src/config.rs          "tray" and [tray]
examples/tray_item.rs  a tray item that can do everything, also badly
```
