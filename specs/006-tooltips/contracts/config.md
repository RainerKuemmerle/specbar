# Config: tooltips

Unknown keys are errors, as everywhere.

```toml
[tooltip]
background = "tooltip"      # a background name, or "none"
padding = [3, 3]            # [x, y] inside the border, 0-1000
font = "Liberation Sans 10"
color = "#e7e7e7 80"
show_delay = 0              # milliseconds, 0-60000
hide_delay = 0              # milliseconds, 0-60000

[clock]
tooltip = "%Y-%m-%d %H:%M:%S"  # strftime; "" for none
```

Launcher and task tooltips have no setting. Only the normal state of the background is used.
