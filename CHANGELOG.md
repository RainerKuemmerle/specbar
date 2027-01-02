# Changelog

What changes for users, newest first. [Releasing](docs/releasing.md) says how a version is made.

## Unreleased

## 0.3.0 (2027-01-02)

- Several items can share one box: `[group.NAME]` with a list of `items`, placed with
  `"group:NAME"`. Clicks, the wheel, tooltips and popups work as before, and the item under the
  pointer is marked.
- The calendar's grid no longer shows square corners behind round labels: with a `radius` there it
  has lines between the cells only.

## 0.2.0 (2026-12-27)

- Round corners: `radius` in `[background.NAME]`, for boxes, cells, the bar, tooltips, menus, the
  calendar, panels and the on-screen display. Without it everything looks as before.
- All mistakes of the configuration are told at once, each with its line, a mark under the wrong
  part and often what was meant.
- `specbar --check [-c FILE]` only checks a file, and also warns of what has no effect.
- A running bar that gets a bad file shows a small warning sign with the first mistake as its
  tooltip. A new colour of themes, `alert`, is for it. A click on the sign opens a window with all
  mistakes, which follows the file and closes once it is right.
- A JSON schema of the configuration for editors, installed by the package.
- A middle click on the clock opens three months, a right click the whole year; they fit
  themselves to the screen. `middle_command` and `right_command` in `[clock]` choose otherwise,
  with `"calendar"`, `"calendar:3"`, `"calendar:12"`, a command or `""`. These two buttons did
  nothing before: also with a `command` of your own on the left click they now open the calendar
  unless you set them.
- The battery that specbar draws can lie on its side: `orientation = "horizontal"` in `[battery]`,
  with the cap on the right, filled from left to right.
- The on-screen display can also show mains power being connected and disconnected (`"power"` in
  `[osd] show`, with the drawn battery) and a switch of the keyboard layout (`"keyboard-layout"`,
  with the fork of labwc). Both are off unless turned on, and need no item on the bar.
- The on-screen display no longer appears at login, or when headphones are plugged in, because the
  stored volume is restored a moment later.
- A further example configuration, `examples/icons.toml`, with glyphs of your own wherever the bar
  takes them.

## 0.1.0 (2026-12-26)

The first release. What was and was not tried is in the "Status" section of the README.

**On the bar**

- A bar on any edge of every monitor, sharp at fractional scales. One number, `size`, makes all of it
  thicker or thinner, and each monitor can have its own.
- Launcher, buttons of your own, taskbar, system tray with menus, battery, and a clock with a
  calendar: week numbers, further time zones, a click copies a day.
- An application menu with categories and search.
- Further items: workspace indicator, volume with a panel, microphone in use, brightness,
  keep-awake and media player.
- With the IPC of a labwc fork: one taskbar box per workspace, and the keyboard layout.
- An on-screen display, off unless turned on: the level when the volume, a mute or the
  brightness changes, by keys or another program (`[osd]`).

**Your own**

- One TOML file, applied when it is saved. A file with a mistake changes nothing.
- Themes, among them the four Catppuccin flavours, and themes of your own, which can start as copies
  of the built-in ones and say that they are light.
- Scripts with icon, tooltip, panel and translations, also with JSON written for waybar; examples for
  processor, memory, temperature, weather, notifications, disks and updates.
- The bar's words in English, German, French, Spanish, Italian, Portuguese, Dutch and Polish. All but
  English are machine-made.
- A guide for those who come [from tint2](https://github.com/RainerKuemmerle/specbar/blob/main/docs/from-tint2.md).

**Running it**

- Packages for Ubuntu 26.04 and 26.10.
- Made for labwc; also tried, without a screen, in sway, niri and Wayfire
  ([what works in each](https://github.com/RainerKuemmerle/specbar/blob/main/docs/compositors.md)).
- The bar starts again after a crash. Idle, it wakes about once a minute, for the clock.
- `specbar --info` prints what a report of a problem needs and checks a configuration file;
  `--version` and `--help`.
