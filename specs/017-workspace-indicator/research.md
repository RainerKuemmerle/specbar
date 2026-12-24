# Research: Workspace indicator

## R1 Fast scrolling

`handle.activate` takes effect later, so a second notch computed from the reported current
workspace would repeat the first one. A `wl_display.sync` does not help: the compositor may send
the workspaces' `done` from an idle callback, after the sync's. So the bar remembers what it asked
for and counts from the last of these. A report of one of them drops it and those before; another
change of the current workspace (keyboard, another client) drops all, as does the pointer leaving
the module, so that a request the compositor merged away cannot linger.

One activation is sent per pointer frame, for the workspace that all its notches lead to.

## R2 Grid

Rows and columns are screen rows and columns on every edge, filled in reading order. "Across" and
"along" the bar matter only for fitting: across, cells shrink and then reflow; along, they shrink
and then page, as hiding workspaces silently for good would make them unreachable. Alternatives:
a `+N` cell like the taskbar's (rejected: it costs a cell and the wheel already pages);
unbounded length (rejected: 64 workspaces would push the taskbar and clock off the bar).

## R3 Occupied

Only windows the IPC placed on a listed workspace count. The taskbar's rule of showing windows it
cannot place in the current box does not apply: the current cell needs no mark to be noticed, and a
mark would then appear without the IPC knowing.
