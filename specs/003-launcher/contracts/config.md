# Contract: configuration added by the launcher

Extends [002 config](../../002-bar-with-clock/contracts/config.md).

```toml
[panel]
items = ["launcher", "taskbar", "clock"]   # the default
icon_theme = "Adwaita"
hover_icon_asb = [100, 0, 10]              # [alpha 0..=100, saturation, brightness -100..=100]
pressed_icon_asb = [100, 0, 25]

[launcher]
apps = [
    "/usr/share/applications/firefox.desktop",
    "/usr/share/applications/org.gnome.Nautilus.desktop",
    "~/.local/share/applications/editor.desktop",
]
icon_size = 24                             # 1..=256; smaller if the bar is narrower
background = "box"                         # a background name, or "none"
icon_background = "item"
padding = [5, 5]                           # [x, y], inside the border
spacing = 1                                # between icons
icon_asb = [100, 0, 0]
terminal = ["x-terminal-emulator", "-e"]   # before the command of a Terminal=true entry
```

A missing or unusable entry is a warning, `specbar: PATH: reason`, not an error.
The commands get `XDG_ACTIVATION_TOKEN` and `DESKTOP_STARTUP_ID` when a token was obtained, and
neither variable otherwise.
