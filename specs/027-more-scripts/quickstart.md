# Checks by hand: More example scripts

`cargo test --test example_scripts`, and in the rig with made-up `dunstctl`, `df` and `apt-get`
in `PATH` (never the real ones): each item, its tooltip, and hidden when there is nothing.
`gdbus monitor` against a private bus: the lines for the name and for a signal.

## Results

- `cargo test --test example_scripts`: 4 passed, with made-up `gdbus`, `dunstctl`, `df` and
  `apt-get` and no bus.
- The script with the real `gdbus` on a private bus, a stub `dunstctl`, a made-up owner of the
  name and an activation file for it that leaves a mark: without an owner nothing is printed or
  started; then the bell, the crossed-out bell with 3, `{}` when the owner leaves, the bell again
  when it returns; never a mark. A plain `gdbus monitor` there did leave one, which the first
  version of the script used: fixed.
- Rig, debug build, `SYMBOLS=unicode`, the four programs made up: the three items with their
  tooltips; a click on the notification item ran `dunstctl set-paused toggle`; disk and updates
  items gone once there was nothing to show. `scripts/screenshots.sh` shows them with Nerd Font
  symbols.
- Not tried: a real dunst, apt or full disk.
