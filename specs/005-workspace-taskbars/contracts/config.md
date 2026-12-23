# Configuration added by M4

Extends the files of 002, 003 and 004.

| Key | Default | Meaning |
|---|---|---|
| `taskbar.current_background` | `"active"` | box of the current workspace; a background name or `"none"` |

`taskbar.background` is the other boxes and the flat list. Boxes are `panel.spacing` apart.
`padding`, `spacing` and the task keys apply within each box.

## Environment

`LABWC_IPC_SOCK`: the IPC socket, set by labwc. Unset or empty: the flat list, no attempts.
