# Research: Media

Read on 2026-12-25.

## MPRIS 2 (specifications.freedesktop.org/mpris/latest/)

- Index page: names begin with `org.mpris.MediaPlayer2.`, further instances add a dotted suffix;
  the object is `/org/mpris/MediaPlayer2`.
- `Player_Interface.html`: `PlaybackStatus` is `Playing`, `Paused` or `Stopped`. `Metadata`,
  `PlaybackStatus`, `CanPlay`, `CanPause`, `CanGoNext`, `CanGoPrevious` announce changes with
  `PropertiesChanged`; `Position` and `CanControl` do not. `CanControl` false means no methods and
  all other `Can*` false. `PlayPause` has no effect and may fail when `CanPause` is false, so a
  player that can only play is sent `Play`. `Next` and `Previous` keep the paused state.
- `Media_Player.html`: `Identity` is the display name.
- Metadata (wiki.freedesktop.org/Specifications/mpris-spec/metadata/): `xesam:title` string,
  `xesam:artist` list of strings, `xesam:album` string.

## playerctld (altdesktop/playerctl, playerctl/playerctl-daemon.c)

It owns `org.mpris.MediaPlayer2.playerctld` on a connection of its own, forwards method calls to
the player it holds active and re-emits that player's `PropertiesChanged`; with no player its
methods fail. So it is always a mirror. **Decision**: never a player. Alternative: show only it
when present, which would make the bar depend on its choice and leave nothing to exclude.

## Which signals, without polling

One match for `NameOwnerChanged` with `arg0namespace='org.mpris.MediaPlayer2'`, one for
`PropertiesChanged` on the object path. `Seeked` is not asked for, `Position` never used.
A signal that concerns something shown marks the player, which is then read whole with
`GetAll`, as the tray and UPower clients do: nothing can drift.

## Wheel gestures

A frame gives whole notches (`pointer::Scroll`), and a swipe gives many frames. `wl_pointer.axis`
carries the time of the event: events less than 250 ms apart are one gesture. No timer.
Alternative: `axis_source`/`axis_stop`, which only fingers have and not all compositors send.

## Connection

The tray's connection and stream belong to its future, which is made and dropped with the tray
item. Sharing one would couple the two modules' reconnects and queues for the price of one
socket and its buffers: a second connection.
