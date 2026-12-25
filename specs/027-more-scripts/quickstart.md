# Checks by hand: More example scripts

`cargo test --test example_scripts`, and in the rig with made-up `dunstctl`, `df` and `apt-get`
in `PATH` (never the real ones): each item, its tooltip, and hidden when there is nothing.
`gdbus monitor` against a private bus: the lines for the name and for a signal.

## Results

- `cargo test --test example_scripts`: 4 passed, with made-up `gdbus`, `dunstctl`, `df` and
  `apt-get` and no bus.
- `gdbus monitor` against a private bus: **not done**, refused by the permission rules of the
  agent session.
- Rig: **not done**.
