<img src="docs/images/banner.svg" width="100%" alt="The word specbar; the stem of the b is a vertical bar with workspaces, windows, battery and clock. A status bar for Wayland, in the spirit of tint2.">

# specbar

A status bar, vertical or horizontal, for people who miss their
[tint2](https://gitlab.com/o9000/tint2) bar on Wayland: launcher, one taskbar per workspace, system tray, battery, volume and clock with a calendar, on
compositors with layer shell.

<img src="docs/images/desktop.png" width="800" alt="specbar on the left edge of a desktop with three windows: launcher with a start menu button, four workspace boxes, a screenshot button, tray, battery, volume and clock">

| Workspaces | Launcher | Tooltip | Tray |
|---|---|---|---|
| <img src="docs/images/workspaces.png" width="63" alt="the boxes of two workspaces with window icons"> | <img src="docs/images/launcher.png" width="285" alt="launcher icon under the pointer with the tooltip Files"> | <img src="docs/images/tooltip.png" width="480" alt="tooltip with a window title beside its task"> | <img src="docs/images/tray.png" width="200" alt="three tray icons, with the tooltip of the first"> |

<img src="docs/images/menu.png" width="360" alt="the menu of a tray icon, with check marks and an open submenu"> <img src="docs/images/battery.png" width="230" alt="the battery icon below the tray, with its tooltip: 72 %, discharging, 3 h 10 min left"> <img src="docs/images/battery-drawn.png" width="328" alt="the drawn battery at 56 % with a tooltip for two made-up batteries, and the same charging with a bolt and plugged in with a plug"> <img src="docs/images/app-menu.png" width="360" alt="the application menu beside its button: categories with an open submenu, and entries to lock and shut down">

<img src="docs/images/calendar.png" width="330" alt="the calendar beside the clock: a month with week numbers, weekends in red, today marked, the pointer on a day, and a clock of New York below">

<img src="docs/images/scripts.png" width="220" alt="three script items above the clock: processor load, memory in warning colour and temperature, with a tooltip"> <img src="docs/images/weather.png" width="330" alt="the weather: a partly cloudy symbol and 21°, with a tooltip of the forecast (made-up data)"> <img src="docs/images/forecast.png" width="330" alt="the forecast panel: the weather of now, five hours and five days (made-up data)"> <img src="docs/images/media.png" width="520" alt="a bar along the top with a made-up track in the media item and its tooltip, two waiting notifications, a disk 92 % full and three updates"> <img src="docs/images/power.png" width="220" alt="the brightness at 45 % and the keep-awake button switched on"> <img src="docs/images/volume.png" width="270" alt="the volume icon with its tooltip: Built-in Audio Analogue Stereo, 45 %"> <img src="docs/images/volume-panel.png" width="300" alt="the volume panel: output slider at 45 % with two devices, microphone slider at 80 % with two devices, and Open mixer"> <img src="docs/images/buttons.png" width="160" alt="a button of one's own under the pointer, with its tooltip Screenshot"> <img src="docs/images/keyboard-layout.png" width="150" alt="the keyboard layout DE above the clock, with its tooltip German">

<img src="docs/images/horizontal.png" width="800" alt="specbar at the bottom of the screen: launcher, four workspace boxes side by side, a button, tray, battery, volume and a one-line clock, with the calendar open above the clock">

The same bar with `position = "bottom"`. The focused window is highlighted, a minimized one faded, and the yellow note is shown on all
workspaces, so it is in every box. The volume and the two buttons are not in the defaults. The
pictures come from a headless compositor, with test windows, tray items, a made-up battery, weather and
sound server (the keyboard layout from a second compositor nested in the first), and icons drawn for them ([scripts/screenshots.sh](scripts/screenshots.sh)), with
the fonts of the tint2 look; the defaults use your generic fonts.

## Themes

`theme = "NAME"` gives the bar, tooltips, menus and calendar one look: the default (tint2's), or
[Catppuccin](https://github.com/catppuccin/palette) Latte, Frappé, Macchiato or Mocha with a
choice of accent, or a [theme file](docs/configuration.md#theme-files) of your own. Colours can
also be named once in a [`[palette]`](docs/configuration.md#theme-and-palette).

| default | Latte | Frappé | Macchiato | Mocha |
|---|---|---|---|---|
| <img src="docs/images/theme-default.png" width="170" alt="bar and calendar in the default theme"> | <img src="docs/images/theme-latte.png" width="170" alt="bar and calendar in Catppuccin Latte, light"> | <img src="docs/images/theme-frappe.png" width="170" alt="bar and calendar in Catppuccin Frappé"> | <img src="docs/images/theme-macchiato.png" width="170" alt="bar and calendar in Catppuccin Macchiato"> | <img src="docs/images/theme-mocha.png" width="170" alt="bar and calendar in Catppuccin Mocha"> |

## What it does

- One bar on every monitor, on the left, right, top or bottom edge, 42 px thick unless set
  otherwise, sharp at fractional scales. Popups open away from the edge.
- **Launcher** from `.desktop` files; the started application gets the focus.
- **Application menu**, if a button asks for it (`menu = "apps"`): the installed applications by
  category, search by typing, and lock, log out, suspend, restart and shut down as commands of
  your own ([`[app_menu]`](docs/configuration.md#app_menu)).
- **Buttons** of your own, an icon or glyph and a command, among the launcher icons or in boxes
  anywhere in the bar.
- **Taskbar** with one icon per window. Click to focus or minimize, middle click to close, right
  click to maximize, wheel to show or minimize. Too many windows are paged behind `+N`.
- **One box per workspace** with its windows, and a click to switch (needs a
  [labwc fork](#requirements)).
- **Workspace indicator**, if you add it: a cell per workspace in a row, a column or a grid,
  with number or name, click and wheel to switch.
- **System tray** for StatusNotifierItem applications, beside waybar's or alone, with their
  menus, submenus and check marks; <kbd>Esc</kbd> closes a menu. Icons that a theme has only as
  `-symbolic` are drawn in the bar's text colour.
- **Battery** as one icon for level and charge, a font's glyph or specbar's own drawing filled to
  the exact level, with percentage and time in its tooltip (and a line for each of several
  batteries), a warning when low and notifications for mains power (needs UPower).
- **Volume** of the default output, if you add it: wheel to change, middle click to mute, click
  for a panel with sliders for output and microphone, the choice of device and your mixer
  (needs PipeWire's PulseAudio server or PulseAudio). A **microphone in use** icon can appear
  while a program records.
- **Brightness** of a laptop's screen, if you add it: wheel to change, never to black.
- **On-screen display**, if you turn it on: a short popup with the level when the volume, a mute or
  the brightness changes, by your keys or another program, so that you need no `swayosd` or `wob`
  ([`[osd]`](docs/configuration.md#osd)).

  <img src="docs/images/osd.png" width="320" alt="the on-screen display at the bottom of the screen: a speaker, a level bar and 60 %">
- **Keep-awake**, if you add it: one click stops the screen from locking and turning off.
- **Media**, if you add it: the title and artist of what a player plays (MPRIS), click to play or
  pause, wheel for the next or previous track ([`[media]`](docs/configuration.md#media)).
- **Keyboard layout**, if you add it: `EU`, `DE` and so on, click or wheel to switch (needs a
  [labwc fork](#requirements)).
- **Scripts** of your own, if you add them ([`[script.NAME]`](docs/configuration.md#scriptname)):
  their text, icon, tooltip and state on the bar, also
  from JSON written for waybar, and a small [panel](docs/configuration.md#a-panel-on-a-click) on
  a click; [examples](examples/scripts) for processor, memory,
  temperature, the weather, dunst's notifications, full disks and pending apt updates
  ([the last three](docs/configuration.md#notifications-disks-and-updates)). A script brings its
  [translations](docs/translating.md#translations-for-scripts) in a folder beside it: copy the
  examples together with their folder `translations`, or they speak English.
- **Weather**, as such a script ([setting it up](docs/configuration.md#the-weather)): symbol
  and temperature, the forecast for three days in the tooltip, and a click for a panel with the
  next hours and the coming days. specbar itself never goes
  online; the script sends the coordinates you give it to
  [Open-Meteo](https://open-meteo.com/) (free for non-commercial use;
  [weather data by Open-Meteo.com](https://open-meteo.com/), CC BY 4.0).
- **Clock** with up to four lines, in any time zone and language; one line by default in a
  horizontal bar.
- **Calendar** on a click on the clock: week numbers, weekend colour, today marked, months by
  arrows, wheel and keys, further clocks of other zones; a click on a day copies its date. Or a
  command of your choice instead.
- **Tooltips** for windows, launcher icons, buttons, tray icons, the battery, the volume, the
  media player and the clock.
- **Your language:** the bar's own words in English, German, French, Spanish, Italian,
  Portuguese, Dutch or Polish, by the session's locale or
  [`language`](docs/configuration.md#language). All but English are machine-made
  ([translating](docs/translating.md)).
- **Themes** and a palette of named colours, see above.
- Sizes, colours, fonts, formats and task mouse actions are set in one TOML file. Save it and
  the bar follows; no restart.
- **One number for a thicker or thinner bar:** icons, text, cells and spacing
  [follow `size`](docs/configuration.md#sizes-that-follow-the-bar); a size that you set stays.
- **Per monitor:** another edge, size or set of modules, or no bar
  ([`[[monitor]]`](docs/configuration.md#monitor)).
- **Starts again after a crash**, and gives up if it keeps crashing.
- Driven by events: idle, it wakes once a minute for the clock.

## Status

Young. **It has not been used as a daily bar**:
try it beside your bar first ([switching](docs/switching.md)).

- **Missing:** a sign on the bar itself that the saved configuration has a mistake
  (it is only named on standard error).
  Sizes that follow `size` were looked at from 24 to 72 with the default fonts, in headless
  screenshots, not on a real screen or with other fonts than DejaVu and Ubuntu Mono; below 24
  text may be cut. A thick bar with many modules needs a long edge: what does not fit is cut off
  at the end.
  The themes were checked by screenshots and by calculating contrast, not on a real screen.
  The script module was tried with its examples and test scripts, not with other people's.
  The notification, disk and update scripts were run from a bar in the headless rig with made-up
  `gdbus`, `dunstctl`, `df` and `apt-get`, never against dunst or apt; how the notification
  script listens was also checked with the real `gdbus` and a made-up daemon on a private bus.
  The weather script was tested with made-up and recorded answers and a made-up `curl`; it has
  not run against the real service from a bar, on a real network or across a real suspend.
  The forecast panel, like the script, saw only made-up and recorded weather, in tests and in the
  headless rig; it was not tried on a real screen, with touch or against the real service.
  The on-screen display was tried only in tests and the headless rig, with made-up sound servers
  and backlights: never with real volume or brightness keys, a sound card, a laptop's backlight,
  two real monitors or a lock screen. A sound server that sets a device's stored volume right
  after the device appears, as at login, may make it show up then.
  The media item was tried only with made-up players, in tests and in the rig: never with a
  real player, a browser or a real `playerctld`, nor with a real touchpad.
  Brightness was tried only with a made-up backlight and a made-up logind, never a real one;
  keep-awake with labwc in a headless session and `swayidle`, not with another compositor.
  The keyboard layout was tried in a headless labwc and one nested in it, never with a real
  keyboard: its own switching keys only through a test build with a made-up keyboard.
  The application menu was tried with made-up applications and stand-in commands, never with a
  real desktop's set of them or a real lock, suspend or shut down, and typing with a virtual
  keyboard (US and German layouts). Input methods (IBus, Fcitx) do not work in its search, and
  the search does not ignore accents.
  Translations beside a script of one's own were tried in tests and the headless rig only.
  **All translations are machine-made.** No native speaker has
  checked French, Spanish, Italian, Portuguese, Dutch or Polish. They were looked at
  in headless screenshots only.
- **Tested** only in a headless labwc with software rendering, on one developer's machine:
  virtual pointer, virtual outputs, screenshots. There it was compared with tint2
  ([side by side](docs/from-tint2.md#side-by-side)), and went through reconfiguration, outputs
  coming and going, scale changes, its services restarting, hundreds of windows and some minutes
  of random input without a crash or growth ([numbers](docs/performance.md)). Those long runs
  were of the left bar. The right, top and bottom bars were checked by screenshots at scales 1
  and 1.5, with popups also on 640x480 and 360x640 outputs, and by tests. The workspace indicator was
  tried the same way, on all four edges and two virtual outputs. So were reloading, the
  `[[monitor]]` sections and the restart after a crash, which was provoked by signals.
- **Not tried:** real hardware output, hotplug of a real monitor and its description, suspend
  and resume, touch, days of running, and any compositor other than labwc. The Debian package
  was built on Ubuntu 26.04 (amd64) and run from its unpacked files, never installed. The tray was tried on a private bus
  against test items and one real application; `nm-applet` only registered there.
  The battery was tried only against a made-up UPower: no real discharge, charge or unplugging,
  and no machine with two batteries.
  The volume was tried against private PulseAudio and PipeWire servers with silent test outputs,
  never with a sound card, real speakers, a microphone or a bluetooth device; so plugging in and
  choosing real devices is untested. The volume panel was tried the same way; on PipeWire
  without a session manager, so what WirePlumber does with a chosen device is untried. The
  microphone-in-use icon never saw a real program record. The calendar's clipboard was
  tried with `wl-paste`, not with a clipboard manager in daily use.
- **CI** and the packages it is to build for each release are set up but have never run on GitHub.

## Requirements

- A Wayland compositor with `zwlr_layer_shell_v1`. The taskbar also needs
  `zwlr_foreign_toplevel_manager_v1`; without it, it stays empty.
- To build: Rust 1.89 or newer (as `Cargo.toml` declares; only recent stable releases have been
  used), a C toolchain for linking, and the development files of libxkbcommon (Debian and
  Ubuntu: `libxkbcommon-dev`).
- Fonts: any. The defaults ask for `monospace` and `sans-serif`. With a
  [Nerd Font](https://www.nerdfonts.com/) installed, battery and volume use its glyphs; without
  one, or for the battery with `icons = []`, specbar draws them itself. Glyphs on your own buttons need the font that has them.
- For the battery: UPower; for its messages `notify-send` and a notification daemon.
- For the weather script: `curl` and `jq`.
- For the volume: a PulseAudio-compatible sound server; `pavucontrol`, or a mixer of your choice,
  for "Open mixer".

**Workspace boxes are optional and need a patched labwc.** Which window is on which workspace
comes from an IPC that exists only in the
[`rainer/ipc` branch of a labwc fork](https://github.com/RainerKuemmerle/labwc/tree/rainer/ipc)
(commit `a9bbdff8` or later). Upstream labwc does not have it. There, and on other compositors,
specbar shows one list of all windows. The workspace indicator works without it, except for its
marks on workspaces with windows.

**The keyboard layout item needs more of that IPC**: its requests for input devices, which are
in the maintainer's own `rainer/ipc` branch (commit `f9a2afa4` or later) but not published yet.
With the published branch and everywhere else the item is not shown.

## Build and install

```sh
git clone https://github.com/RainerKuemmerle/specbar.git
cd specbar
cargo install --locked --path .      # installs to ~/.cargo/bin/specbar
```

Try it from a terminal in your session with `~/.cargo/bin/specbar`; stop it with Ctrl-C.

### Debian package

**Ready-made packages** for the current Ubuntu LTS and the current Ubuntu release (26.04 and 26.10,
amd64) are attached to each [release](https://github.com/RainerKuemmerle/specbar/releases); there is none yet.
Take the file with your Ubuntu's number in its name and run `sudo apt install ./FILE.deb`. There
is no package for 24.04: its Rust is too old to build specbar.

**To build it yourself**, `debian/` makes a package from a clone. It needs `debhelper`, `python3`,
Rust 1.89 or newer and `dpkg-dev`, and `dbus` for the tests.

```sh
cargo vendor                        # optional: the crates into vendor/, for a build without network
dpkg-buildpackage -b -us -uc        # add -d if your Rust comes from rustup, not from packages
sudo apt install ../specbar_*.deb
```

Without `vendor/`, cargo downloads the crates named in `Cargo.lock` while the package is built,
which Debian's own build servers would not allow. The Rust libraries are linked into the program;
their licences are collected into `/usr/share/doc/specbar/third-party-licenses.gz`. The program
is then `/usr/bin/specbar`, so use that path below. `DEB_BUILD_OPTIONS=nocheck` skips the tests.

## Start it with labwc

Add to `~/.config/labwc/autostart`:

```sh
mkdir -p "$HOME/.cache"
"$HOME/.cargo/bin/specbar" >"$HOME/.cache/specbar.log" 2>&1 &
```

It takes effect at the next login. A bar you already run there stays unless you remove its line;
[switching](docs/switching.md) has the steps, the checks and the way back.

specbar needs no help to come back after a crash. The process you start only watches over a
second one of the same name, which is the bar; `ps` shows both, and `pkill -x specbar` ends both.
It starts the bar again after a panic or a fatal signal, at most three times within a minute, and
never after a configuration or usage error, SIGTERM, SIGINT or the end of the compositor.
Programs you started from the bar keep running.

## Configure it

Without a configuration file you get the defaults: a tint2 look with generic fonts, no launcher
entries, the taskbar, the tray, the battery and the clock with its calendar. Name your
applications in `~/.config/specbar/config.toml`:

```toml
[panel]
items = ["launcher", "taskbar", "tray", "battery", "volume", "clock"] # volume is opt-in

[launcher]
apps = ["/usr/share/applications/firefox.desktop"] # your .desktop files
```

For another edge, set `position` and, if 42 px is not what you want, `size`:

```toml
[panel]
position = "top" # "left", "right", "top" or "bottom"
size = 36
```

`size` is enough: icons, text and spacing follow it
([details](docs/configuration.md#sizes-that-follow-the-bar)).

<img src="docs/images/sizes.png" width="148" alt="the same bar three times side by side, 30, 42 and 52 thick: icons and clock text grow with it">

30, 42 and 52 thick from one configuration. In the thickest, the four windows of the first
workspace no longer fit at full size, so their icons shrink, as in any full task list.

[examples/config.toml](examples/config.toml) has every default.
[examples/tint2.toml](examples/tint2.toml) is a complete example in the style of a tint2 bar:
launcher, start and screenshot buttons, volume, a calendar; its comments say which
programs and fonts it expects. specbar reads the file when it
starts and again [whenever it changes](docs/configuration.md#changing-it-while-specbar-runs).
[Switching](docs/switching.md) says how to try it beside your bar.

## Documentation

- [Configuration](docs/configuration.md): every key, with default and example
- [Switching from another bar](docs/switching.md)
- [Translating](docs/translating.md): the languages, and how to add or correct one
- [Coming from tint2](docs/from-tint2.md)
- [Troubleshooting](docs/troubleshooting.md)
- [Performance](docs/performance.md): wakeups and memory, beside waybar and tint2
- [Changelog](CHANGELOG.md), and [how a release is made](docs/releasing.md)

## How it is made

specbar is an experiment in agentic development. AI agents (Claude, by Anthropic, through Claude
Code) write the specifications, plans, code, tests and documentation, following GitHub's
[Spec Kit](https://github.com/github/spec-kit) (specify, plan, tasks, implement), under human
direction: a human sets the goals, the roadmap, the project's constitution and the decisions.

You can check this: each feature has its documents in [specs/](specs/), the rules are in the
[constitution](.specify/memory/constitution.md), the tests are in [tests/](tests/) and beside the
code, and the commits name the model in `Co-Authored-By` lines.

What it means for trust: do not assume that a human has reviewed every line. Automated tests and
checks in a headless compositor are the main evidence that it works. Read the code before you
rely on it.

**Contributions** are held to the same constitution and checks, whoever or whatever writes them:
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` must pass. The
tests need `dbus-daemon`, `jq` and a font, such as DejaVu.
labwc does not accept AI-generated contributions, so nothing from this project, including what
concerns the fork, should be submitted there.

## Licence

[MIT](LICENSE). The colours of the Catppuccin themes are Catppuccin's, also
[MIT](LICENSE.catppuccin).
