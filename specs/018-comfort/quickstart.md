# Manual checks: Comfort

Run on 2026-12-24 in `scripts/headless-labwc.sh` with the fork's labwc, one or two virtual
outputs, a private session bus, a made-up UPower and sound server, two `tray_item`s, two
windows of `toplevels`, stub commands.

## Reloading

1. Start with no configuration directory: defaults. Write one: every module appears.
2. `position = "bottom"`, `size = 36`: both bars move and resize in place.
3. `[[monitor]]` by name (other edge, size, items), by description with `bar = false`: as set.
4. Output 2 off and on: it gets its section again.
5. `broken [`: the bar stays, one TOML error on standard error. A good file applies again.
6. Calendar, tray menu and tooltip open while the file is saved: calendar and menu close; the
   bar under the pointer works on.
7. 520 reloads of a release build, switching between four configurations which add and remove
   every module: RSS 15.7 to 15.9 MB, 26 to 28 descriptors, no children, SIGTERM then status 0.
8. 100 removals and returns of tray, volume and battery: 25 descriptors with them, 21 without;
   the watcher's bus name is released without the tray; one low-battery command in all.

## Restart

1. Start a program from the launcher, then SIGKILL the bar: a new bar within 2.5 s; the program
   still runs, once.
2. SIGABRT, then SIGKILL twice: restarted twice, then `too often; giving up`, status 137.
3. SIGTERM and SIGINT: status 0. Broken configuration: 1. Unknown option: 2. No process left.

## Unchanged configuration

The bar of the build before this feature and of the new one, same rig and configuration: no
pixel differs. Idle wakeups, CPU time and memory: [performance](../../docs/performance.md).

## Package

`dpkg-buildpackage -b -us -uc -d` on a copy of the tree with `vendor/` and an empty `CARGO_HOME`
(debhelper 13 unpacked beside it, not installed): the tests pass in the build, lintian
`--pedantic` reports nothing, the unpacked `usr/bin/specbar` draws its bar in the rig and ends
with status 0. `harfrust` 0.5.2 ships no licence file; the collected file names its licence only.

## Not tried

A real monitor (hotplug, make and model in the description), a real dotfile manager's switch
(symlink swaps are unit tests), installing the package.
