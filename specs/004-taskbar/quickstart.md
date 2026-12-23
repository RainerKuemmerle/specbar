# Manual verification: Taskbar

In `scripts/headless-labwc.sh` with `examples/toplevels` and stub desktop files.

1. **Geometry**: the same windows in tint2 (X11) and specbar; compare pixels.
2. **Look**: active, minimized, hover, pressed; scales 1, 1.25 and 2; two outputs.
3. **Actions**: each button and the wheel; check the window's state with `wlrctl toplevel find` and
   the client's own log.
4. **Parents**: a dialog; minimize and restore through the parent's task.
5. **Many windows**: small output; shrinking, `+N`, paging.
6. **Redraws and icons**: retitle and count commits; install a desktop file while running.

## Results

Run on 2026-12-23 against headless labwc with `examples/toplevels` and stub desktop files.

| Check | Result |
|---|---|
| 1. Against tint2 17.0.1, 3 windows | box, cells (34 px, 1 apart) and icons (x 6..37, rows 65..96, 100..131, 135..166) equal |
| 1. 29 windows | cells equal (22 to 23 px); icons 22 px where tint2 crops its 32 px ones, as intended |
| 1. Colour | tint2 paints its only desktop's box as current (background 2); specbar uses background 1, as specified |
| 2. Look | active, minimized (35 %), hover, pressed, generic icon; scales 1, 1.25 and 2; both of two outputs show all windows, and a click on the second acts |
| 3. Actions | left minimizes the focused window and restores it, middle closes (a client that refuses stays), right maximizes and restores, wheel notches and touchpad travel minimize and focus; no request for a state already reached; press and release on different tasks does nothing |
| 4. Parents | a dialog gets no task, its parent's shows active; left minimizes both and restores them |
| 5. 20 windows, output 300 px high | pages of 9 with `+11`; the page follows the focus; a click on `+11` focuses the first of the next page |
| 6. Titles | 10 title changes: the events arrive, no commit |
| 6. Installation | a window of an unknown id gets the generic icon; after adding its desktop file, a new one gets the file's icon |
| SC-004 | 30 s idle with 3 windows: 1 wakeup |
| SC-002 | effects seen within the scripts' 0.6 s wait; latency not measured |

`tests/taskbar.rs` covers what the rig cannot: no window protocol, `finished`, windows vanishing
while a button is down, odd event orders and more than 256 windows.

Not verified: a real touchpad or high-resolution wheel (only the virtual pointer and unit tests),
real applications and their ids, windows on other workspaces, a real monitor, and `set_rectangle`
having an effect (labwc ignores it).
