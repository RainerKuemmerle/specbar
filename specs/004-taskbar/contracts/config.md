# Configuration: taskbar

Extends `specs/002-bar-with-clock/contracts/config.md`. Lengths are logical pixels.

| Key in `[taskbar]` | Default | Meaning |
|---|---|---|
| `background` | `"box"` | behind the tasks |
| `padding` | `[0, 0]` | `[x, y]` inside the border |
| `spacing` | `1` | between tasks |
| `task_size` | `34` | height of a task, 1 to 256 |
| `task_min_size` | `18` | smallest height before tasks are paged, 1 to 256 |
| `task_padding` | `4` | from the task's left border to the icon |
| `task_background` | `"item"` | a task |
| `active_background` | `"task-active"` | the focused one |
| `minimized_background` | `"item"` | a minimized one |
| `icon_asb` | `[90, 0, 0]` | as tint2's `task_icon_asb` |
| `active_icon_asb` | `[100, 0, 0]` | |
| `minimized_icon_asb` | `[35, 0, 0]` | |
| `mouse_left` | `"toggle_iconify"` | |
| `mouse_middle` | `"close"` | |
| `mouse_right` | `"maximize_restore"` | |
| `mouse_scroll_up` | `"toggle"` | |
| `mouse_scroll_down` | `"iconify"` | |

Actions: `"none"`, `"close"`, `"toggle"` (show and focus), `"iconify"`, `"toggle_iconify"`,
`"maximize_restore"`.

The icon is as large as the task inside its borders, at most as wide as the box; it shrinks with
the task. The `+N` of the paged list uses the clock's `color` and first font.
