# Implementation Plan: Script module

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-24

## Design
- `src/script/output.rs`: parsing, bounding and cleaning; `src/script/mod.rs`: the runner on the
  loop (pipes and a pidfd as event sources, timers for interval, time-out, pace and backoff).
  No Wayland.
- `src/wayland/app/scripts.rs`: which scripts run, their faces (wrapping needs the fonts), mouse.
- `layout.rs`: one item kind, `Script`.
- **Guard**: each command runs under `sh`, leader of its own group, which holds a subshell
  reading a pipe from the bar. If the bar goes, however it goes, the pipe closes and the subshell
  kills the group. Rejected: `PR_SET_PDEATHSIG`, which reaches only the direct child and needs
  `unsafe` in `pre_exec`. Cost: two more small shells while a script runs.
- A child is reaped only after its group is killed, so the group number cannot be another's.

## Constitution check
Lean: everything is an event source; `interval` is polling of what has no events (processor,
memory, sensors), chosen by the user, and nothing runs without a script configured. No new
dependencies (`serde_json`, `rustix` are in). Robust input: output is bounded and cleaned, and
tested with malformed input. Pass.
