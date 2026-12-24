# Research: Comfort

## What to watch
**Decision**: inotify on the directories that decide what the path means: walking it component by
component, the parent of every symbolic link, the directory of the final file, and, where a
component is missing, the deepest directory that exists. Each watched directory also reports its
own removal and renaming. After any relevant event the whole set is built again. A watch is added
before the name in it is looked up, so no change falls between.

**Why**: it covers in-place writes, rename-over, delete and recreate, a directory made later, and
swapped links (managers of dotfiles), and stays silent otherwise: for a plain
`~/.config/specbar/config.toml` only that directory is watched, not the busy ones above it.
**Limit**: renaming a plain directory higher up (`mv ~/.config elsewhere`) is not noticed.
Watching every ancestor would wake the bar for every file in the home directory.

## Half-written files
**Decision**: read 100 ms after the last event. A new regular file waits up to 2 s for its
closing write, and a removal 1 s for the replacement. Writing in place raises no event until the
file is closed.

## Applying a new configuration
**Decision**: compare the parsed `Config` with the one in use; if different, replace it, drop
everything derived from it (icons, entries, metrics, popups, pointer state) and bring services
and bars in line. Services that stay wanted keep running. The same code arranges bars on
hotplug. Rejected: restarting the process (loses windows' page, tray state, battery warnings).

A layer surface is changed in place (anchor, size, exclusive zone), not recreated, so that the
reserved space is never released in between.

**Protocols no longer wanted** (window list, workspaces) are told to `stop` and bound again when
wanted, from the globals remembered from the registry.

## Per-monitor sections
**Decision**: `[[monitor]]` with `name` (connector) and/or `description` (substring of
`wl_output.description`, which wlroots builds from make, model and serial). First match wins.
A section changes `position`, `size`, `items`, or removes the bar. Rejected: tables keyed by
connector name, which leave no room for matching by description.
A module runs if any section or the general panel has it, so that unplugging a monitor does not
restart the tray.

## Restart after a crash
**Decision**: the process started is a small supervisor; it runs the same program again as the
bar (marked by `SPECBAR_SUPERVISOR=<its pid>`, which the child checks against its parent) and
waits. It restarts after a panic (status 101) or SEGV, ABRT, BUS, ILL, FPE, TRAP, SYS, KILL, at
most 3 times in 60 s, 1 s apart; anything else is passed on as its own status. SIGTERM and SIGINT
are forwarded. The bar asks to get SIGTERM if the supervisor dies.

**Why**: works from labwc's `autostart`, from a terminal and under anything else, without setup.
Rejected: a systemd user unit (autostart is no service; needs the session environment imported,
and is not there on every system); a shell loop (every user writes their own); `fork` (needs
`unsafe`, for a saving of well under a megabyte); re-exec from a signal handler (unsafe and
fragile).

The supervisor runs the program by the path it was started from, so that `pgrep specbar` finds
both and a restart after an upgrade runs the new version.

## Debian package
**Decision**: `debian/` with debhelper, format `3.0 (native)`. `cargo build --locked`; offline if
`vendor/` exists (`cargo vendor`), else the crates come from the network. Licence texts of the
linked crates are collected at build time into the package. Rejected: depending on Debian's
`librust-*` packages (several crates are not packaged in the needed versions).
