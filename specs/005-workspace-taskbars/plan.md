# Implementation Plan: One taskbar per workspace

**Branch**: `005-workspace-taskbars` (on `main`) | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)

## Summary

Workspaces come from `ext-workspace-v1`. Which window is on which comes from the IPC of labwc,
matched by the Wayland object id of each window's `wlr-foreign-toplevel` handle. The taskbar item
draws one box per workspace, or M3's flat list whenever placement is not available.

## Technical Context

**Language/Version**: stable Rust, edition 2024

**Primary Dependencies**: existing; `wayland-protocols` (`ext::workspace`, feature `staging` already
on). **New: `serde_json`**, to read the IPC's JSON. The standard library has no JSON; `toml` cannot
read it; a hand-written parser of untrusted data would be worse than the widely used one, which
bounds recursion and reuses `serde`, already present. `rustix` gains its `net` feature, for a
connect that cannot block (std's `UnixStream::connect` waits for a full backlog).

**Testing**: `cargo test`: units; a fake IPC socket on a zruntime loop; the binary against the fake
compositor and fake IPC together. Rig with the fork's labwc for behaviour and pixels.

**Constraints**: one thread, never blocking; no new idle wakeups; all IPC input bounded.

## Constitution Check

- **I Lean, event-driven**: all input is events; the tree is read on an event only, at most one
  request in flight. Timers exist only while a reply is awaited or a reconnect is pending. No
  polling. New dependency justified above.
- **II Robust IPC**: bounded size, typed parsing, unknown fields, types and changes ignored,
  reply timeout, bounded backoff, flat list meanwhile. specbar defines no protocol.
- **III Upstream-friendly**: **the gap**: `ext-workspace-v1` lists workspaces and
  `wlr-foreign-toplevel-management` / `ext-foreign-toplevel-list` list windows, but none of them
  says which window is on which workspace (nor which is on all), and there is no published
  extension that does. Hence compositor-specific IPC. It is optional: without it the bar works as in
  M3. It speaks the fork's IPC, so it needs no private patch for core features; nothing is sent to
  the labwc project, and no GPL code is copied.
- **IV Tests**: framing, parsing, placement races, client behaviour and the binary are tested.

Re-checked after design: no deviations.

## Project Structure

```text
src/workspaces.rs          model of ext-workspace: pending until done, order, current
src/wayland/workspaces.rs  binds it, feeds the model, activate + commit
src/ipc/protocol.rs        frames and the tree: pure, bounded
src/ipc/client.rs          socket on the loop: subscribe, read, timeout, backoff
src/placement.rs           applies a tree to the windows; builds the boxes
src/windows.rs             gains each window's place and last-use stamp
src/layout.rs              boxes, `Part::Box`
src/wayland/app.rs         wiring and clicks
src/apps.rs, desktop.rs    the program name of `Exec`
tests/ipc.rs, tests/workspaces.rs
```

Design: [research.md](research.md), [data-model.md](data-model.md),
[contracts/config.md](contracts/config.md), [quickstart.md](quickstart.md).

## Complexity Tracking

None.
