# Implementation Plan: Other compositors

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-26

## Summary

The bar asks for exclusive keyboard interactivity while one of its popups holds a grab, and
takes the grab one `wl_display.sync` later. A rig script runs other compositors. No new
dependency, no new protocol.

## Constitution Check

Lean: a commit and a sync for each opening, nothing while idle. IPC: none added. Standard
protocols only (layer shell, xdg popups); no compositor is detected or treated apart. Tests ship
with the change. labwc stays the reference. No deviation.

## Design

- `App::update_keyboard`, once a turn after all popups are opened and closed: the bars with a
  grab popup ask, all others give back. So no way of closing needs code of its own.
- `Popup::new` with a grab only creates the objects; `Popup::start` grabs and commits, on the
  `done` of the sync that `update_keyboard` sends behind the request.
- `scripts/other-compositors.sh`: the compositor inside the headless labwc's session, with its
  own HOME, runtime directory and no seat. Processes are found at the end by a variable in
  their environment, as wrappers leave children behind.

## Project Structure

`src/wayland/{bar,popup}.rs`, `src/wayland/app.rs`, `src/wayland/app/{keyboard,menu}.rs`,
`examples/toplevels.rs`, `tests/{calendar,appmenu,escape,volume_panel,script_panel}.rs`,
`tests/common/`, `scripts/other-compositors.sh`, `docs/compositors.md`.
