# Checking the tray

Only in the headless rig, which has its own session bus. Never on the live bus.

```sh
cargo build --bins --examples
scripts/headless-labwc.sh SCRIPT   # runs specbar and target/debug/examples/tray_item
```

## Results

2026-12-23, headless labwc (fork), two outputs of 1280x800, `tray_item` items and, for real
applications, `nm-applet --indicator` and a password manager with a throwaway home, both without a system
bus.

| Step | Result |
|---|---|
| alpha (pixmap), beta (by path, theme name), gamma (theme path, overlay), delta (passive) | three or four icons of 24 px, by title, above the clock; delta hidden |
| resting on alpha | tooltip "Alpha" / "bold & more" beside it, markup gone |
| left, middle, right click, wheel | `Token …`, `Activate 21 675`; `SecondaryActivate`; `ContextMenu`; `Scroll 1`, `Scroll -1` |
| left click on an item without `Activate` | `ContextMenu` |
| NeedsAttention, delta turns active, one item crashes, one quits | shown at once; gone at once |
| the watcher's properties | the live items, host registered, version 0 |
| scale 1.5 beside scale 1 | sharp on both, same tray |
| nm-applet | registers by path (`/org/ayatana/NotificationItem/nm_applet`), Passive without NetworkManager, so hidden |
| password manager | registers by name; its icon shows; gone when it ends |

Not tried: any application with a real profile, waybar beside specbar (the
tests play another watcher), a real desktop session.

Release builds, two minutes idle in the rig, against the build before this feature:

| | wakeups | RSS | private anonymous | threads |
|---|---|---|---|---|
| before | 4 | 8.8 MB | 1.35 MB | 1 |
| with the tray, no items | 4 | 10.4 MB | 1.40 MB | 1 |
| with three items | 4 | 10.3 MB | 1.38 MB | 1 |

The 1.6 MB are code of zbus; the binary grew from 8.5 to 11.0 MB.
