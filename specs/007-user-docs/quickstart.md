# Quickstart: check M5.5

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
LABWC_BIN=<fork's labwc> scripts/screenshots.sh   # twice, and compare
```

1. Look at every image in `docs/images/`.
2. From a clean clone: `cargo install --locked --path . --root DIR`. In the rig, with the
   README's minimal configuration and `DIR/bin/specbar &` in labwc's `autostart`, open windows
   and take a screenshot.

## Results

2026-12-23, headless.

1. Images looked at. A second run: workspaces, launcher and tooltip identical; the desktop image
   differs in 146 pixels, the clock. Sizes 5 to 56 kB.
2. Clone of `e6b2dc1`, built in 4 minutes. Started from `autostart` under the fork's labwc: two
   workspace boxes, two windows, clock in the configured font; the only message is that
   `firefox.desktop`, the example's entry, is not on this machine. Under `/usr/bin/labwc`, whose
   IPC is older: also `it knows none of the windows`, as the troubleshooting guide says.
3. `tests/docs.rs` seen failing for a removed row, a wrong default, a wrong background default,
   an example that does not parse and a broken link.

Not tried: `git clone` from a public URL (there is none), `~/.cargo/bin` as the install
directory, a real labwc session, Rust 1.89.
