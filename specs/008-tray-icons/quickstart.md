# Checking the tray

Only in the headless rig, which has its own session bus. Never on the live bus.

```sh
cargo build --bins --examples
scripts/headless-labwc.sh SCRIPT   # runs specbar and target/debug/examples/tray_item
```

## Results

(recorded after implementation)
