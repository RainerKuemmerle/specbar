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

