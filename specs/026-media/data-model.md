# Data model: Media

**Player**: `id` (never reused), bus name, owner (unique name), `identity`, status (`Playing`,
`Paused`, `Stopped`), `title`, `artist` (joined by ", "), `album`, `can_control`, `can_play`,
`can_pause`, `can_next`, `can_previous`, `used` (a counter's value, 0 for never).

- Listed from its appearance; shown and choosable only once it has been read.
- `used` gets the next value when a read finds that it started or stopped playing, or finds it
  playing for the first time.
- **Shown**: among the playing ones, else among all, the largest `used`; then the largest `id`.
- Removed when its name loses its owner; a new owner is a new player.
- A second name of an owner already listed is not listed.

**Command**: `(id, PlayPause | Next | Previous)`, turned into `Play` or `Pause` or nothing as
the player's `Can*` allow.
