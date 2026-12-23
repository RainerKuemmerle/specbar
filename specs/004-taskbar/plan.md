# Implementation Plan: Taskbar, one flat list

**Branch**: `main` | **Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md)

## Summary

A `taskbar` panel item. The window list comes from `zwlr_foreign_toplevel_management_v1` into a
window model that knows nothing about drawing. The app turns it into a list of tasks (window, icon,
state); the layout draws any such list into a box, so M4 can draw several boxes with subsets.

## Technical Context

Rust (stable), one thread on `zruntime`. No new dependency: `wayland-protocols-wlr` already has the
protocol.

## Constitution Check

| Principle | Check |
|---|---|
| I Lean | Events only. Bars are redrawn only when the task list they show changes. Application files are indexed lazily; new ones are found by comparing directory times when an unknown id appears, not by polling. |
| II Robust IPC | Windows, strings, parent chains and application files are bounded; `finished`, late and odd event orders are handled. |
| III Upstream | A wlr protocol, optional at runtime. No standard protocol gives the window list with activation and close (`ext-foreign-toplevel-list` only lists). |
| IV Tests | Model, sorting, icon matching, layout, paging, scrolling and configuration have unit tests; the protocol is played by the fake compositor. |

Deviation, as in M2: desktop files and icons are read on the loop thread. A few hundred small local
files, once, and again only after installations. No violation after design.

## Structure

```text
src/windows.rs            windows, their state, order and parents; no Wayland types
src/apps.rs               application id to icon name: lazy, bounded index of .desktop files
src/wayland/toplevels.rs  the protocol: handles, events into the model, requests
examples/toplevels.rs     rig client with several windows, driven by commands on stdin
tests/taskbar.rs          the binary against the fake compositor
```

Changed: `Cargo.toml` (`rustix` `net` for the tests), `config.rs` (`[taskbar]`), `layout.rs` (task cells, paging, `ItemId.group`),
`pointer.rs` (wheel and touchpad to notches), `desktop.rs` (icon and `StartupWMClass` of a file),
`icons/` (does a name exist), `wayland/app.rs` (wiring, seat version 8, axis events).

## Design notes

- A target's `ItemId.index` is the window's own number, never its position: a click cannot reach
  a window that slid under the pointer. `ItemId.group` names the box; the flat list has one, 0.
- Hover is re-evaluated after each layout, as tasks move under a resting pointer.
