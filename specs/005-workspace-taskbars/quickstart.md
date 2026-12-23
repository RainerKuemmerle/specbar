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

2026-12-23, labwc `a9bbdff8` built from `../labwc`, four workspaces, 1280x800, scale 1,
screenshots looked at. All passed unless said.

1. Four windows, three with one id and title, moved to other workspaces: each in its box.
2. tint2 17.0.1 with four desktops: box rows 0-190, 193-383, 386-575 and 578-767 in both. Border
   shades differ by up to 5 of 255 on the current box and 1 elsewhere (cairo's rounding).
3. Sticky in every box, and after switching; off: only on the current one. Minimized windows stay
   in their box. Rename, two alike, a fifth workspace, then only two: boxes and windows followed.
4. Left on a free box switches; right, middle, wheel there do nothing. In other boxes: left
   switches and focuses (restoring a minimized one, not minimizing an active sticky one), wheel
   and right switch and act, middle closes without switching. Press, then release elsewhere:
   nothing.
5. 14 windows in one box: pages with `+9` and `+5`; the click pages, and from another workspace
   switches.
6. Two outputs, one unplugged and plugged again: both bars alike.
7. `/usr/bin/labwc` 0.20.3 (older tree without `handles`): flat list, said once on stderr. The
   same with the bar in its own PID namespace.
8. Idle, 4 workspaces and 2 windows, debug build: no wakeup in 30 s between minute ticks.

Not tried: the live session; scales other than 1 with boxes; a real loss of the IPC while labwc
runs (covered by the fake socket tests); touchpad scrolling on boxes.
