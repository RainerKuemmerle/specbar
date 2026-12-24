# Implementation Plan: Workspace indicator

**Feature**: `017-workspace-indicator` | **Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md)

## Technical context

Rust, the existing crates; **no new dependency**. Affected: `config.rs`, `layout.rs`,
`wayland/app.rs`, `wayland/app/tooltips.rs`, `ipc/client.rs`, new `indicator.rs`.

## Design

- `src/indicator.rs`, no Wayland and no drawing: the cells to show (label, current, occupied) from
  `Workspaces` and the placed tasks; the grid arithmetic; and the workspaces asked for but not
  yet reported, for scrolling.
- `layout.rs` draws the grid in the bar's frame and registers a target per cell
  (`Part::Box`, `group` = workspace), then one for the whole module so that the wheel works
  between cells.
- `app.rs` binds `ext_workspace_manager_v1` when the taskbar has the IPC **or** the module is
  shown. With `mark_occupied`, the IPC client and the toplevel manager are started too, even
  without a taskbar. Cells are recomputed where the taskbar's boxes are, and the bar is marked
  dirty only when they differ.

## Constitution check

I: events only; no timer, no new source; nothing changes without the item. II: names bounded and
cleaned, at most 64 workspaces. III: ext-workspace-v1 (standard); the IPC only for the optional
mark. IV: unit, layout and fake-compositor tests in the same change. No deviation.
