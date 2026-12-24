# Configuration

```toml
[button.start]
icon = "view-app-grid-symbolic"
menu = "apps"                  # instead of command

[app_menu]
width = 280                    # 160 to 800
lock_command = "..."           # these five: none by default
logout_command = "..."
suspend_command = "..."
restart_command = "..."
shutdown_command = "..."
```

`command` and `menu` exclude each other; one of the two is required. The other commands of a
button stay usable with `menu`. Looks come from `[menu]`, the terminal from `launcher.terminal`.
