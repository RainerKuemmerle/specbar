# Checks: Brightness and keep-awake

1. `cargo test --test brightness --test keep_awake`
2. Rig with labwc (fork, wlroots 0.20.1) and `swayidle -C /dev/null timeout 2 ...`: click the
   button, then wait 4 s after the last input.

## Results, 2026-12-24

| State | swayidle |
|---|---|
| off | idle |
| on | awake |
| on, output powered off (`wlopm`) | awake |
| on, only output disabled (`wlr-randr --off`) | idle |
| on, output enabled again | awake |
| on, after `labwc` reconfigure, after a reload of specbar | awake |
| off again | idle |
| on, then the bar crashed and was restarted | idle |

Not tried: a real backlight, the real logind, another compositor.
