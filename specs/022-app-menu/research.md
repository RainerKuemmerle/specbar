# Research: App menu

## Keyboard

- **Decision**: libxkbcommon through `xkbcommon`. The keymap the compositor sends is kept as its
  file descriptor and compiled at the first key pressed in the menu; the compiled state and the
  compose table are dropped when the menu closes. Keymaps over 1 MiB are refused.
- **Dead keys**: the compose table of the locale is loaded when the first key that starts a
  sequence is pressed, not before.
- **Repeat**: `wl_keyboard.repeat_info` gives rate and delay; a sleep on the loop while a key is
  held. A rate of 0 means no repeat.
- **Alternatives**: a parser of our own (keysym tables, types, groups: large and fragile);
  only US letters by evdev code (wrong for every other layout); `text-input-v3` (needs an input
  method to be running, so it cannot be the only way).
- **Delivery**: the keyboard reaches the bar through the popup's grab, as Escape in tray menus
  shows. That text arrives in labwc is verified in the rig (quickstart).

## One menu code

Tray menus are `Entry` trees shown by `src/wayland/app/menu.rs`. The application menu builds the
same trees locally, so a submenu opens without asking anyone, and launching replaces the D-Bus
click event. Keyboard movement is for the application menu only: tray menus behave as before.

## Size of the popup

The first level keeps its width (`app_menu.width`) and the height it opened with (at least 12
rows where there is room), so that it does not jump while typing, also beside a bar at the
bottom, where it grows upwards. Submenus are measured once.

## Reading the applications

All on the first opening, kept until a directory changes. A few hundred small files from the
page cache take milliseconds (measured, quickstart); reading in the background would add a state
for a saving nobody sees. Bounds: 4096 files, 1 MiB each, depth 2.

## Icons

Decoding dozens of SVG icons takes longer than a frame. A level is drawn at once without the
icons that are not cached; they are then loaded a few milliseconds at a time between loop turns,
and the level is drawn again.

## Watching

`watch::Files` watches names. It learns to watch a directory's every name; a missing directory
is covered by the existing walk, which watches the first missing part.
