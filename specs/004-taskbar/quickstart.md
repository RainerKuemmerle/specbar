# Manual verification: Taskbar

In `scripts/headless-labwc.sh` with `examples/toplevels` and stub desktop files.

1. **Geometry**: the same windows in tint2 (X11) and specbar; compare pixels.
2. **Look**: active, minimized, hover, pressed; scales 1, 1.25 and 2; two outputs.
3. **Actions**: each button and the wheel; check the window's state with `wlrctl toplevel find` and
   the client's own log.
4. **Parents**: a dialog; minimize and restore through the parent's task.
5. **Many windows**: small output; shrinking, `+N`, paging.
6. **Redraws and icons**: retitle and count commits; install a desktop file while running.
