# Implementation Plan: Keyboard layout

**Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md) |
**Contract**: [contracts/ipc.md](contracts/ipc.md)

## Summary

1. labwc fork, branch `rainer/ipc-keyboard-layout` (worktree `../labwc-keyboard-layout`): in
   `src/ipc.c` `GET_INPUTS`, the `input` event and the one command; a bit per subscribed event;
   `ipc_input_changed()` called where the keyboard's state can change.
2. specbar: item `keyboard-layout`, fed by the existing IPC connection.

## Technical context

Rust stable; C (labwc, wlroots 0.20, json-c). New direct dependency: `roxmltree`, to read the XKB
registry; it is built already for `resvg`, and the standard library has no XML. No timer is added:
everything is an event. The only file reads are the registry, once.

## Structure

- `src/ipc/protocol.rs`: the message types, parsing of keyboards, events and command replies.
- `src/ipc/client.rs`: what is wanted (windows, layouts), the replies awaited, `Update::Layouts`,
  `switch(Step)`.
- `src/keyboard.rs`: the layouts and their short names (registry); no Wayland or drawing.
- `src/config.rs`: `Item::KeyboardLayout`, `[keyboard_layout]`.
- `src/layout.rs`: a text item in a box.
- `src/wayland/app/layouts.rs`: the face, click, scroll and tooltip.
- labwc: `src/ipc.c`, `include/ipc.h`, one call each in `src/seat.c` and `src/input/keyboard.c`,
  `t/ipc.c`.

## Constitution check

- I: events only; the bar redraws only on change. Pass.
- II: replies and events are bounded and parsed without panic; a connection without `input` works on;
  loss hides the item and reconnects with the existing backoff. The additions are documented in the
  contract; they only add message types, so the magic string is the version. Pass.
- III: no Wayland protocol tells the layout (documented gap; `wl_keyboard` reports modifiers only to
  the focused client, which a bar is not, and cannot switch). Optional at run time. No upstream
  submission: the branch stays local. Pass.
- IV: tests with the made-up server and the made-up compositor, `t/ipc.c` in the fork; key switching
  checked in the rig. Pass.
