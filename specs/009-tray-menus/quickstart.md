# Quickstart: Tray menus

`cargo test`, then in the headless rig (private bus) `specbar` and
`target/debug/examples/tray_item Alpha menu`. Check: right click opens beside the bar; entries,
separators, marks and icons; submenu on resting; click reaches the item; click elsewhere closes;
top, middle and bottom of the bar; `menu=huge`, `menu=deep`, `menu=hang`, `quit` while open.

## Results

2026-12-23, headless labwc (fork), private bus, `tray_item` items.

| Case | Result |
|---|---|
| right click at the top and bottom of the bar | menu beside the bar, on the screen; slid up at the bottom |
| separators, check and radio marks, disabled, hidden, icon, `_` label | as specified |
| resting on "More", then "Deeper" | submenus to the right, two deep; `AboutToShow`, `opened`, `closed` arrive |
| click an entry | `Token …`, `Event 1 clicked`, `Event 0 closed` |
| click on the desktop; press on the bar | menu closed, nothing else |
| `LayoutUpdated` while open | redrawn |
| `menu=huge` (3000 entries) | 512 kept, screen high, wheel and arrows scroll; up within 200 ms in a release build |
| `menu=deep`, `menu=hang` | cut; nothing opens and the next click works |
| item quits while open | menu gone |
| all outputs off while open, then on | bar alive, `closed` sent, menus work again |
| second output, scale 1.5 beside 1 | right place, sharp |
| A password manager, throwaway home, no system bus | its menu shows; "Toggle window" hides the window |

Release build: 10.4 MB RSS with two items, 11.0 MB after opening the huge menu, one thread; three
wakeups in two idle minutes (the clock's).

Not tried: nm-applet's menu (the applet is passive without NetworkManager, which the rig does not
let it reach), items without a `dbusmenu` beyond the test item, a real desktop session,
touch, and a submenu flipping at a screen's right edge (the bar is on the left).
