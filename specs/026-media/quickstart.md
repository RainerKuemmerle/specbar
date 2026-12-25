# Checks by hand: Media

In the rig only (`scripts/headless-labwc.sh`), players made up with
`target/debug/examples/fake_player NAME`, which reads commands on standard input
(`status`, `title`, `artist`, `album`, `quit`) and prints what it is asked.

1. No player: no item. Start one: symbol (and text on a top bar).
2. Click: it is asked `Pause`/`PlayPause`; wheel down/up: `Next`/`Previous`.
3. Two players: play the second, pause it: the first still playing is shown.
4. Hover: tooltip with title, artist, album, name.
5. Left, top and a scale of 1.5; themes default, frappé, latte.
6. Idle wakeups with a paused player (`/proc/PID/task/*/status` over 60 s), and RSS.

## Results

- Unit tests and the configuration test pass.
- `tests/media.rs`, 11 tests on private buses: the bus client against made-up players (choice,
  calls, names, exclusions, nonsense, 20 players, hung, flood, bus lost and back, no bus) and a
  bar with a fake compositor (click, wheel gesture, tooltip, quiet when nothing changes, reload).
- Rig with `fake_player` (commands on standard input, `quit` leaves): left and bottom bar in the
  default, Frappé and Latte themes with tooltip; right and top; scale 1.5; long titles; no
  item without a player; click paused and played; notches and a swipe asked `Next`, `Previous`,
  `Next`. Item 3 (two players) only in the tests.
- Wakeups and memory: in [docs/performance.md](../../docs/performance.md).
- Not tried: a real player or `playerctld`, a real touchpad.
