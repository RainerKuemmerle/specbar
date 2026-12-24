# Manual checks: workspace indicator

Headless rig, the fork's labwc, desktops `1 web mail 4`, `items = ["workspaces", "taskbar",
"clock"]`, 2026-12-24. Screenshots were viewed.

| Step | Result |
|---|---|
| Start with windows on 1 and web, `mark_occupied` | Four cells, 1 current, marks on 1 and 2 |
| Click cell 2; three notches down at once; six up; two down | web, 4 (stops), 1, mail |
| Switch to 1 by key, one notch down | web |
| Rest the pointer on cell 2 | Tooltip "web" |
| `labwc --reconfigure` with six, two and four names | Cells follow |
| Send a window to mail | Its mark moves there |
| `columns = 2` and `label = "name"` on all four edges at scales 1 and 1.5 | Grid and names as specified, inside the thickness |
| Two outputs, click on one | Both bars show the new workspace |
| Without `LABWC_IPC_SOCK` | No marks; click works |
| `size = 22`, `columns = 4` | One column |
| Long name, a name with U+202E | Cut off at the end, tooltip whole; the override is dropped |
| 64 workspaces, left and top; 45 notches down | Half the bar, numbers legible, the page with 46 |
| Without the module, against the build before it: default config, left and top, scales 1 and 1.5 | 0 differing pixels (one shot differed in the clock's minute only) |
| The same, `WAYLAND_DEBUG=1` | The same globals bound |
| The same, idle for 90 s | 24 context switches each |

Not tried: real hardware, a touchpad on the indicator, another compositor.
