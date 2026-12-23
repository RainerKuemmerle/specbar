# Quickstart: verifying M1

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo build
scripts/headless-labwc.sh <script>    # never run specbar on the live session
```

Checks in the headless rig, with results recorded below:

1. Screenshot with defaults; compare the clock box with tint2.
2. Screenshots at scale 1, 1.25, 1.5 and 2, zoomed in.
3. Maximize a window; it must start at x = 42.
4. Two outputs; remove one, remove all, add again.
5. Pointer: hover, press, release inside and outside; command runs once, no zombie.
6. Minute change updates the clock; idle wakeups over several minutes.
7. Time zone change through a substitute zone file (`SPECBAR_ZONE_FILE`).
8. Bad configuration and unknown argument.

## Results
