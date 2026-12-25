# Research: More example scripts

Read on 2026-12-25.

- **dunst's signals** (dunst 1.12.2, `src/dbus.c`, `src/queues.c`): on
  `org.freedesktop.Notifications`, object `/org/freedesktop/Notifications`, interface
  `org.dunstproject.cmd0`: setting `paused` or `pauseLevel` emits `PropertiesChanged`;
  `signal_length_propertieschanged()`, called from `queues_update()`, emits it when
  `displayedLength`, `historyLength` or `waitingLength` differ. So no polling is needed.
- **dunstctl** (man page and the installed shell script): `is-paused`, `count waiting`,
  `set-paused toggle`, `history-pop`, `close-all`. Each is a `dbus-send`, which would start a
  daemon by activation if none owns the name.
- **Listening**: `gdbus monitor --session --dest org.freedesktop.Notifications --object-path ...`
  prints a line for each signal and for the name gaining and losing its owner. The wording of
  those lines is GLib's `gdbus-tool.c` as remembered, **not checked**: the check on a private
  bus was refused by the session's permission rules (quickstart.md). Whether `gdbus monitor`
  starts a daemon by activation is not checked either.
- **apt** (`apt-get(8)`, `--simulate`): no locking, no change, works without root; an upgrade
  is a line `Inst NAME [OLD] (NEW ORIGIN ...)`. `apt list` warns that its interface is not
  stable. **Decision**: `apt-get -s -qq dist-upgrade`, run once an hour.
- **df**: `df -P -k PATH` is POSIX: one line, the fifth column the percentage used.
