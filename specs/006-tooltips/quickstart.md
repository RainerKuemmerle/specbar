# Quickstart: check M5

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo build --examples && cargo build
```

In the rig (`scripts/headless-labwc.sh`), with stub launcher entries and
`examples/toplevels`:

1. Hover launcher, tasks, `+N`, clock, empty space; compare with tint2 (CLAUDE.md).
2. Titles: long, multi-line, control characters, Hebrew, Arabic, CJK, emoji, markup.
3. Change a title and close a window under the pointer; click; wheel.
4. Scale 1.5; two outputs, unplug the one with the tooltip.
5. Wakeups before, with the clock's tooltip and after; RSS before and after in a release build.

## Results
