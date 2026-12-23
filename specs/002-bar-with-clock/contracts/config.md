# Contract: command line and configuration

## Command line

```text
specbar [-c PATH | --config PATH]
```

| Outcome | Status | Standard error |
|---|---|---|
| Unknown argument, or `--config` without a path | 2 | `specbar: ...` |
| Configuration unreadable or invalid | 1 | `specbar: PATH: ...`, with line and key |
| Compositor lacks a required protocol | 1 | `specbar: the compositor does not offer NAME` |

Other outcomes: [001 cli](../../001-project-skeleton/contracts/cli.md).

Default path: `$XDG_CONFIG_HOME/specbar/config.toml`, or `~/.config/specbar/config.toml`. A missing
default file means built-in defaults; a missing explicit file is an error.

## File

The keys of the launcher and of icons are in
[003 config](../../003-launcher/contracts/config.md), those of the taskbar in
[004 config](../../004-taskbar/contracts/config.md).

Every key is optional and keeps its default. Unknown keys are errors. Lengths are logical pixels.

```toml
[panel]
width = 42                      # 1..=1000
items = ["launcher", "taskbar", "clock"]  # top to bottom; "taskbar" fills the rest
padding = [0, 0]                # [x, y]
spacing = 2                     # between items
background = "none"             # a background name, or "none"

[background.box]                # replaces the built-in "box"
fill = "#181818 85"             # "#rrggbb" and an optional opacity in percent
border = "#303030 85"
border_width = 1                # 0..=100
pressed = { fill = "#303030 85", border = "#606060 85" }   # also: hover

[clock]
background = "box"
padding = [1, 1]                # [x, y], inside the border
spacing = 0                     # between lines
color = "#e7e7e7 80"
command = "gsimplecal"          # left click, run by `sh -c`; "" for none
lines = [                       # 1 to 4 lines
    { format = "%d %b", font = "UbuntuMono Nerd Font Mono 8" },
    { format = "%H:%M", font = "UbuntuMono Nerd Font Mono 10" },
]
```

`hover` takes unset values from the normal state, `pressed` from `hover`. A font is a family name
followed by a size in points.

Built-in backgrounds (from the reference tint2rc):

| Name | tint2 id | Used by |
|---|---|---|
| `box` | 1 | clock, launcher, taskbar; tray later |
| `active` | 2 | active workspace, battery (later) |
| `task-active` | 3 | later |
| `item` | 5 | launcher icons, tasks |
| `tooltip` | 6 | later |

tint2's urgent background (4) is not defined, as urgency is a known gap.
