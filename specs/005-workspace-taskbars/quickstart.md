# Quickstart: check M4

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo build --examples && cargo build
```

In the rig, with `LABWC_BIN` set to a build of the fork and `LABWC_CONFIG` to a directory whose
`rc.xml` names four workspaces and binds keys (driven with `wlrctl keyboard type K modifiers
SUPER`) to `GoToDesktop`, `SendToDesktop` (`follow` no), `ToggleOmnipresent`, `Iconify` and
`Reconfigure`:

1. Windows with equal ids and titles (`examples/toplevels`); move some; screenshot each step.
2. Compare boxes with tint2 (CLAUDE.md), 4 desktops.
3. Toggle sticky; switch; rename and add a workspace and reconfigure; minimize.
4. Click empty boxes, and tasks in other boxes with each button and the wheel.
5. Many windows in one box.
6. Two outputs.
7. `/usr/bin/labwc` (older IPC): the flat list.
8. Idle wakeups with windows open.

## Results

(filled in by the verification task)
