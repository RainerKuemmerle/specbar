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
- **Listening** (GLib 2.88, checked on a private bus, quickstart.md):
  `gdbus monitor --session --dest NAME --object-path PATH` prints `The name NAME is owned by :1.2`,
  `The name NAME does not have an owner` and a line `PATH: INTERFACE.SIGNAL (...)` per signal,
  through a pipe at once. **It starts a daemon by D-Bus activation** if nothing owns the name.
  `gdbus wait --session NAME` (without `--activate`) waits for an owner and starts nothing; the
  monitor started after it starts nothing later, also when the owner goes.
- **apt** (`apt-get(8)`, `--simulate`): no locking, no change, works without root; an upgrade
  is a line `Inst NAME [OLD] (NEW ORIGIN ...)`. `apt list` warns that its interface is not
  stable. **Decision**: `apt-get -s -qq dist-upgrade`, run once an hour.
- **df**: `df -P -k PATH` is POSIX: one line, the fifth column the percentage used.
