# Research: M4

Observed on 2026-12-23 with the fork's labwc (`a9bbdff8`), wlroots 0.20.1 and tint2 17.0.1 in the rig.

## R1 ext-workspace in labwc

One group; workspaces announced in configured order, with name, state and `activate` capability;
no coordinates, no ids. Reconfiguring renames in place, appends or destroys. **Order**: by
coordinates if every workspace has them, else announcement order, which is labwc's order and the
order of the IPC tree. Workspaces of all groups are shown (labwc has one); `hidden` ones are not.

## R2 The IPC

`labwc-ipc` + u32 length + u32 type, host order, then JSON (`src/ipc.c`). `SUBSCRIBE` 2 with
`["window"]`, `GET_TREE` 4, event `0x80000003` (`new`, `close`, `move`, `sticky`). The tree is
root → outputs → workspaces → `floating_nodes`; every output repeats the workspaces. A window has
`handles: [{pid, id}]`, one per client that bound the toplevel manager, and `sticky`. Minimized
windows stay listed. Switching workspace moves sticky windows (a `move` event) and nothing else.

**When to read**: on connect, on any window event, when a new handle is announced, and when the
workspace list changes (a rename has no window event). Not on a mere switch.

## R3 Matching workspaces

A tree workspace is the ext workspace with the same name and, among equal names, the same position.
Names survive a different order; the position settles duplicates. Resolved when a tree is applied,
to the ext workspace's own identity, so that a rename moves nothing.

## R4 Races

The two sockets are not ordered. Rule: **a reply applies only to windows that the bar knew when it
sent the request** (window numbers only grow, so one number says which). Such a handle existed on
the server before the tree was made, and its id cannot have been reused: wlroots keeps the id until
the bar destroys the handle. So a reused id always belongs to a window newer than the request,
which the reply does not touch. A reply made before the latest workspace change is dropped; the
change already asked for another.

| Case | Behaviour |
|---|---|
| tree names an unknown id | ignored; the announcement triggers a read |
| known window, newer than the request | held back until the next reply |
| known window, covered, not listed, never placed | current workspace's box |
| known window, covered, not listed, placed before | stays (it is closing) |
| workspace name does not resolve | stays; a never placed one goes to the current box |
| no reply in 5 s | disconnect: flat list |

**Mismatch** (another PID namespace): if the reply covers windows of the bar, the tree has windows,
and none of the bar's has been matched on this connection, the flat list is shown.

## R5 Bounds and retries

Payload limit 4 MiB, labwc's own write queue limit: a larger reply could not arrive. A tree has one
entry per window and output with the title (at most some 24 kB escaped), so 4 MiB holds hundreds of
windows. Reply timeout 5 s. Backoff 100 ms doubling to 30 s; back to 100 ms after a connection that
had delivered a tree and lived 30 s, so that a peer that answers once and drops cannot make a
tight loop.

## R6 tint2's clicks (observed)

Boxes: equal shares of the taskbar, the first ones a pixel higher, 2 px apart (`panel_padding`'s
third value). Left on free space switches desktop; right and wheel there go to the window manager.
On a task of another desktop, also one shown on all: left, right and wheel first switch to that
desktop (left never iconifies then); middle only closes.

## R7 Switching

`activate` on a toplevel already switches labwc to its workspace and unminimizes. An explicit
`ext_workspace_handle_v1.activate` + `commit` sent first covers the other actions and sticky
windows; requests on one connection are handled in order.

## R8 Exec program names

First word of `Exec` that is not `env` or an assignment, without directory, lower case. Not for
`Terminal=true` entries, nor for interpreters and wrappers (`sh`, `bash`, `env`, `python`,
`python3`, `perl`, `java`, `flatpak`, `snap`). Entries without `NoDisplay=true` win.

## Alternatives

- Placement by title and app id (ambiguous, rejected by the roadmap).
- Matching workspaces by position only: wrong while one is added or removed.
- Keeping the flat list until the first tree: visibly rearranges at every start.
- A thread for the IPC: the constitution of the loop forbids it and nothing needs it.
