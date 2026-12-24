# Checks: Script module

1. `cargo test --test scripts --test script_items`
2. Rig: a bar with the three examples, a long text, a failing command and a JSON line with an
   icon, at `position = "left"` and `"bottom"`; hover one.

## Results, 2026-12-24

2: as specified; "a few words and extraordinarilylongword" became three lines ending in `…` in a
42 px bar and stayed one line at the bottom; the failed one was a dimmed `!`; after stopping the
bar no `cpu.sh` was left. Not tried: waybar scripts of other people.
