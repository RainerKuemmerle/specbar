# Implementation Plan: Tray menus

**Branch**: on `main` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)

## Summary

The tray host reads `com.canonical.dbusmenu` layouts into a bounded tree on request and reports
changes of the watched menu. The bar draws each level of the menu as an `xdg_popup`; the first one
grabs.

## Technical Context

**Language**: stable Rust, edition 2024. **No new dependency**: zbus, and the existing PNG decoder.

**Testing**: units for reading layouts (bounds, wrong types) and for the menu's geometry, hits and
scrolling; `tests/tray.rs` against a private bus for open, events, changes, a hung and a missing
menu; the rig with `examples/tray_item.rs` for grab, placement and dismissal.

**Constraints**: nothing is awaited on the Wayland side; menu signals are matched only while open.

## Constitution Check

- **I**: one match rule, only while a menu is open; timers only for the submenu delay.
- **II**: depth, entries, labels and icons bounded; no answer means no popup, so no grab.
- **III**: xdg_popup and dbusmenu; nothing labwc specific.
- **IV**: tests with the change. Grab and placement need a compositor: recorded in quickstart.md.

No deviations.

## Design

```text
src/tray/menu.rs         GetLayout's answer -> Entry tree, bounded
src/tray/host.rs         OpenMenu, MenuEvent, WatchMenu; MenuChanged
src/menu.rs              one level -> scene, size, hit areas, scrolling
src/wayland/popup.rs     also: child of a popup, input, grab
src/wayland/app/menu.rs  what is open; pointer, delay, changes, closing
src/config.rs            [menu]
```

- The menu is read after the click and opened when the answer is there, so a silent application
  never holds a grab. The grab uses the click's serial.
- Only the first popup grabs. Submenus are its children without a grab: under a popup grab the
  pointer still reaches all of the client's surfaces, and no new input serial is needed for a
  submenu opened by resting. Popups are destroyed deepest first.
- A change re-reads the whole menu (without `AboutToShow`, which some answer with another change),
  one read at a time and no more often than the tray's re-read delay.
