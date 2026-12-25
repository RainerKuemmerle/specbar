# Feature Specification: Media

**Feature Directory**: `specs/026-media` | **Created**: 2026-12-25 | **Status**: Draft
**Input**: Roadmap M15, "Media": every box.

## User Scenarios & Testing

1. **P1 What is playing.** With the item added, the bar shows a play or pause symbol and, in a
   horizontal bar, "Title – Artist". Without a player there is nothing. The tooltip has title,
   artist, album and the player's name. *Test*: a made-up player on a private bus.
2. **P1 Control.** A left click plays or pauses; the wheel goes to the next (down) or previous (up)
   track. *Test*: the made-up player records what it is asked.
3. **P1 Several players.** The playing one is shown; else the one used last. Named players can be
   left out. *Test*: two made-up players, started and paused in turn.
4. **P2 Misbehaving players and bus.** Hung, lying or flooding players and a bus that goes away
   neither stop the bar nor another player. *Test*: each of these.

### Edge Cases

A player without metadata; wrong types; huge strings; many players; one connection owning several
player names; a player that restarts; several playing at once; playerctld running; a player that
cannot pause, cannot skip or cannot be controlled; a touchpad swipe.

## Requirements

- **FR-001** A panel item `media`, off by default (not in the default `panel.items`).
- **FR-002** It is hidden while no player is shown and when there is no session bus.
- **FR-003** A vertical bar shows only the symbol; a horizontal one also "Title – Artist" (only
  what there is of the two; the player's name if neither), cut with an ellipsis to
  `media.max_length` characters (default 30). The symbol and colour differ between playing and not.
- **FR-004** The tooltip has title, artist, album and the player's name, one per line, without
  what is missing. It stays up while the wheel is used.
- **FR-005** A left click pauses a playing player if it can pause, and starts another if it can
  play. Wheel down is next, up previous, if the player can. Nothing is asked of a player that says
  it cannot be controlled.
- **FR-006** One wheel gesture is one step: events closer than 250 ms to the one before belong to
  the same gesture, unless the direction turns. So a touchpad swipe skips one track.
- **FR-007** The shown player is the playing one that started most recently; with none playing,
  the one that played most recently; with none that ever did, the one that appeared last.
- **FR-008** `media.exclude` lists players by their bus name after `org.mpris.MediaPlayer2.`;
  an entry also covers that player's instances (`name.*`).
- **FR-009** `playerctld` is never shown: it only repeats another player. One connection that owns
  several player names is one player.
- **FR-010** What players say is untrusted: at most 16 players; title, artist and album at most
  256 characters each, the name 64; control and reordering characters removed; no markup is
  interpreted; a value of the wrong type counts as absent.
- **FR-011** A player that does not answer within 5 s delays only itself. Signals that come faster
  than 10 a second for one player are gathered.
- **FR-012** Everything is learnt from signals. The position in a track is never read; no timer
  runs while nothing changes.
- **FR-013** A lost session bus hides the item and is connected to again with growing delays.
- **FR-014** It works on all four edges, at fractional scales, and its colours come from the theme.
- **FR-015** README, `docs/` and the screenshots describe it.

## Success Criteria

- **SC-001** An idle bar with a paused or playing player wakes no more than without the item.
- **SC-002** A change of track shows within half a second.
- **SC-003** With a hung and a flooding player beside it, a third is still shown and controlled.

## Assumptions

- Only players on the session bus, by MPRIS. No cover art, no progress, no seeking, no volume.
- A browser's own player and a desktop integration's copy of it are two names: the user excludes
  one (documented).
- `playerctld`'s choice of player (`playerctl shift`) is not followed.
- Its own session bus connection, not the tray's: the tray's lives inside the tray's task.
- A stopped player is still a player and is shown.
