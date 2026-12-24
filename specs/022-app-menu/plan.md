# Implementation Plan: App menu

**Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md) | **Date**: 2026-12-24

## Summary

A button with `menu = "apps"` opens the application menu in the popups of the tray menus. The
menu is a tree of the same `Entry` type that a tray menu is, built from the desktop files; the
popups, layout, scrolling and pointer handling are shared. What is new: reading all desktop
files, a search row, keys interpreted with libxkbcommon, directory watches and icons loaded in
steps.

## Technical context

Rust 1.89, the existing crates, one new one: **`xkbcommon` 0.9** (`default-features = false`),
safe bindings of libxkbcommon. Text from key codes needs the user's XKB keymap; parsing it,
keysym names and compose tables ourselves would be far larger and wrong in corners. The library
is on every Wayland desktop (the compositor and every toolkit link it). New build dependency
`libxkbcommon-dev` (Debian package, CI).

## Constitution check

- I: no polling. Directory changes by inotify, only after the first opening. Timers only while a
  key is held (repeat), the pointer rests (submenu) or icons are still to load. One new
  dependency, justified above.
- II: keymap and desktop files are bounded and may be nonsense; a failure is a message and a
  menu without typing or without the entry.
- III: xdg_popup grab and wl_keyboard only.
- IV: unit tests for reading, tree, search, keys and layout; `tests/appmenu.rs` with the fake
  compositor for the rest.

No deviation.

## Structure

- `src/desktop.rs`: one walk of the `applications` directories (ids, order, bounds), used by
  `apps.rs` too; `listed()` reads what a menu needs of an entry.
- `src/appmenu.rs` (new, no Wayland): the applications, their categories, the search, as
  `tray::menu::Entry` trees with what each leaf starts.
- `src/menu.rs`: `view()` takes its parameters in a struct, gains a header row and a fixed
  height, and reports which rows show.
- `src/keymap.rs` (new, no Wayland): keymap, modifiers, compose; a key code to a `Key`.
- `src/wayland/app/menu.rs`: a menu comes from a tray item or from a button (`Source`).
- `src/wayland/app/appmenu.rs` (new): opening, keys, search, starting, rereading, icons.
- `src/wayland/app/keyboard.rs`: keymap, modifiers, repeat.
- `src/watch.rs`: directories whose every entry counts.
- `src/config.rs`: `button.NAME.menu`, `[app_menu]`.
