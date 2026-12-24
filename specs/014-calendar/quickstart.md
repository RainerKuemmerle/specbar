# Checks: Calendar

Results are added when run.

1. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
2. Rig, scales 1 and 1.5: open, flip months, hover, title, Escape, clicks outside and on the
   clock; screenshots judged; next to the reference program's picture with its settings.
3. Rig, two outputs: opens on the clicked bar; unplugging that output closes it.
4. Rig: `wl-paste` (headless only) after clicking a day.
5. Release build: memory and idle wakeups, closed and open.
