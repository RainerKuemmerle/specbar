# Configuration

specbar reads one TOML file, `$XDG_CONFIG_HOME/specbar/config.toml`, which is usually
`~/.config/specbar/config.toml`. Another file can be given with `specbar -c FILE` (or
`--config FILE`); that one must exist. Without a file all defaults apply.

- specbar **reads the file again when it changes**; there is nothing to restart. See
  [Changing it while specbar runs](#changing-it-while-specbar-runs).
- Every key is optional: write only what you change.
- An unknown key or a bad value is an error. specbar names the line and the key, and does not
  start; a running bar keeps the settings it has. See [troubleshooting](troubleshooting.md).
- Lengths are logical pixels; the output's scale is applied on top. Those of what is on the bar
  [follow `panel.size`](#sizes-that-follow-the-bar) unless set; defaults below are at 42.

The defaults look like a tint2 panel and need nothing from your home directory: the launcher is
empty until you name applications, and the fonts are generic.
[examples/config.toml](../examples/config.toml) lists all defaults in one file.
[examples/tint2.toml](../examples/tint2.toml) is a complete example in the style of a tint2 bar:
launcher entries, a start and a screenshot button, volume, a calendar. Its comments say
which programs and fonts it expects.
[examples/icons.toml](../examples/icons.toml) shows [glyphs of one's own](#battery) wherever
specbar takes them.

## Sizes that follow the bar

`panel.size` alone makes a thicker or thinner bar: what is **on the bar** and that you do not set
follows it. The built-in sizes are for a bar of 42; at another `size` each is multiplied by
`size / 42`, lengths to whole pixels and fonts to half points.

```toml
[panel]
size = 56   # everything on the bar is a third larger
```

**What follows:**

- `panel.padding` and `panel.spacing`
- `launcher` and `tray`: `icon_size`, `padding`, `spacing`
- `taskbar`: `padding`, `spacing`, `task_size`, `task_min_size`, `task_padding`
- the `padding` and fonts of `clock` (and `spacing`), `battery`, `volume`, `microphone_in_use`,
  `brightness`, `keep_awake`, `keyboard_layout` and `media`
- `workspaces`: `padding`, `spacing`, `cell_size`, `font`
- `[button.NAME]`: `font`; `[script.NAME]`: `padding`, `icon_size`, `font`, `glyph_font`

**What does not:** anything that you set, at every `size`. Also the popups, which are read and
not squeezed into the bar (tooltips, tray menus, the application menu, the calendar, the volume
and forecast panels), the [on-screen display](#osd), and border widths.

**Fonts** follow when they are given without a size, or not at all:

```toml
[battery]
font = "UbuntuMono Nerd Font Mono"      # another family; 15 points at size 42, following
[volume]
font = "UbuntuMono Nerd Font Mono 20"   # 20 points at every size
```

A clock line without a size has 8 points if it is the first of `lines` and 9 otherwise.

**Thin bars.** Text is not scaled below 6 points in a vertical bar and 7.5 in a horizontal one.
In a vertical bar other than 42, a line of the clock that follows the bar and is too wide is made
smaller, then broken at its spaces (`26 Dec` becomes two lines), down to 5 points. Sizes from 24
to 72 were checked with the default fonts; below 24 text may be cut. Text of your own, such as
workspace names, a script's output or a font with a size, is cut as in any narrow bar.

> A configuration that has another `size` than 42 and does not set its sizes looks different
> from earlier versions of specbar. To keep it, set the sizes: they are those of `size = 42` in
> [examples/config.toml](../examples/config.toml).

## A small example

```toml
[panel]
position = "bottom"
size = 48

[launcher]
apps = [
    "/usr/share/applications/firefox.desktop",
    "~/.local/share/applications/my-editor.desktop",
]

[clock]
locale = "de_DE"
```

## Changing it while specbar runs

Save the file and the bar follows, within about a second. Nothing is polled: specbar is told of
changes by the kernel.

- A save with a mistake changes nothing, but each bar shows a small warning sign at its start, over
  whatever is there. Its tooltip names the first mistake. A [click on it](#the-window-of-the-mistakes)
  shows them all, and they are printed once on standard error (in the log, if you
  [start it from labwc](switching.md#4-make-specbar-start-with-the-session)). Save a correct file,
  and it applies and the sign goes. The same holds for a theme file in use. The sign's colour is
  the role `alert` of the [theme](#palette).
- The file, or a directory on the way to it, may be a symbolic link: it counts when the link
  is pointed somewhere else.
- A file that is created later counts, also in a directory that did not exist yet. A removed
  default file means the defaults; a file given with `-c` that is removed changes nothing and is
  reported.
- Open tooltips, menus and the calendar close. Windows, tray icons and started programs stay, and
  no battery command runs because of a reload.
- Not noticed: renaming a plain directory far up the path, such as `~/.config` itself. Restart
  specbar after that.
- Desktop files, icon themes and fonts are not watched. Desktop files named in `launcher.apps`
  are read again at the next change of the configuration; a newly installed font needs a restart.

### The window of the mistakes

A left click on the sign opens a window beside the bar with the mistakes, each as
[`--check`](#checking-the-configuration) writes it: file, line and column, the key, the line with a
mark under the wrong part, and often what was meant.

![The window of the mistakes beside the sign](images/mistakes.png)

- Another click on the sign, Escape or a click elsewhere closes it. It never opens by itself.
- It follows the file: after the next save it shows the mistakes there are now, and it closes once
  the file is right.
- What does not fit on the screen is counted ("and 12 more mistakes"), with the command that shows
  all. Warnings are not in it; `--check` tells them too.
- It looks like the [menus](#menu) (colours, border, round corners, padding, font size), in the
  `monospace` font, with `error:` and the marks in the theme's `alert`. The mistakes themselves are
  in English.

## Checking the configuration

```sh
specbar --check               # the file that specbar would read
specbar --check -c new.toml   # another one
```

This checks the file and nothing else: no bar starts, no compositor or D-Bus is needed, no command
runs and nothing is written. All mistakes are told at once, in the order of their lines, each with
the file, line and column, the key, the line itself with a mark under the wrong part, and what is
expected or was perhaps meant. At most 20 are printed; how many more there are is said. After a
syntax error only that one is told. Messages are in English.

Without mistakes it also warns of what stops nothing but is probably not wanted: a button, script
or background that nothing uses, a launcher entry, icon theme or font that is not installed, and a
setting that has no effect beside another one.

| Status | Meaning |
|---|---|
| 0 | No mistake; there may be warnings |
| 1 | A mistake |
| 2 | Wrong arguments |
| 3 | Warnings and no mistake, only with `--warnings-status` |

For a configuration that is generated: `specbar --check -c new.toml && mv new.toml config.toml`.
Mistakes are coloured on a terminal, unless `NO_COLOR` is set or `TERM` is `dumb`.

### In the editor

The package installs a [JSON schema](../schema/specbar.schema.json) of the file as
`/usr/share/specbar/specbar.schema.json`. Editors that use
[Taplo](https://taplo.tamasfe.dev/), such as VS Code with Even Better TOML, complete keys and
mark mistakes while you type if the first line of your file is:

```toml
#:schema file:///usr/share/specbar/specbar.schema.json
```

This has not been tried in an editor. A schema cannot know whether a button, background or colour
that you name exists; `--check` does.

## `[[monitor]]`

By default every monitor has the same bar. A `[[monitor]]` section makes one monitor differ: it
starts from `[panel]` and replaces what it names. Each section needs a `name`, a `description` or
both (then both must match). The first section that matches a monitor applies; a monitor that
none matches follows `[panel]`, and a section for a monitor that is not there is ignored.

```toml
[[monitor]]
name = "eDP-1"          # the laptop's screen: a narrower bar
size = 32

[[monitor]]
description = "U2720Q"  # whatever port it is plugged into: at the bottom, without the tray
position = "bottom"
items = ["launcher", "taskbar", "clock"]

[[monitor]]
name = "HDMI-A-1"       # a projector: no bar
bar = false
```

`wlr-randr` lists the connectors and their descriptions, which hold make, model and serial
number. Connector names can change when monitors are plugged in another way; descriptions do not.
All other settings, such as colours, launcher entries and the clock, are the same everywhere.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `name` | string | required | `"HDMI-A-1"` | The connector, exactly. Not required if `description` is given |
| `description` | string | required | `"U2720Q"` | A part of the monitor's description, with the same case. Not required if `name` is given |
| `bar` | `true` or `false` | `true` | `false` | `false`: no bar on this monitor, and the rest of the section does not matter |
| `position` | `"left"`, `"right"`, `"top"` or `"bottom"` | inherited | `"top"` | As [`panel.position`](#panel) |
| `size` | integer, 1 to 1000 | inherited | `36` | As `panel.size` |
| `items` | list | inherited | `["taskbar", "clock"]` | As `panel.items` |

## Language

The words that the bar writes itself are in your language: English, German, French, Spanish,
Italian, Portuguese (European), Dutch and Polish. All but English are machine-made: see
[translating](translating.md). This key belongs at the top of the file, before the first
`[table]`.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `language` | code | `""` | `"de"` | Of the bar's words: a language such as `"fr"` or `"pt_BR"`, `"C"` for English, or `""` for the session's |

- **The session's** is that of the first of `LC_ALL`, `LC_MESSAGES` and `LANG` that is set, and
  English for `C` and `POSIX`. Otherwise the first language in `LANGUAGE` that specbar has
  comes before it.
- A language or region without a file of its own: `de_AT` is German, `pt_BR` European
  Portuguese, anything else English.
- **What it covers:** tooltips, the application menu, the volume panel, the words of the
  [example scripts](#a-script-and-the-bars-language), and the names of applications from their `.desktop`
  files. Not messages on standard error, and not names that come from elsewhere: devices,
  players, keyboard layouts, tray menus, your own labels.
- **Month and day names** follow `clock.locale` and `calendar.locale` where you set them.
  Without them, an English bar has English names on the clock and those of `LC_TIME` in the
  calendar. A bar in another language has on both the names of `LC_TIME` if the language is the
  session's, and those of the language if `language` sets it.

## Theme and palette

Colours come in three layers; each wins over the one before:

1. the **theme**, `theme = "NAME"`,
2. your **`[palette]`**,
3. **single keys** such as `clock.color`, and your `[background.NAME]` tables.

```toml
theme = "catppuccin-frappe"
accent = "blue"            # instead of the theme's mauve

[palette]
text = "#ffffff 90"        # every text, symbol and symbolic icon
outline = "#ff8800"        # a name of your own

[background.box]
fill = "surface"           # a name, wherever a colour is accepted
border = "outline 50"      # with an opacity that replaces the name's
```

`theme` and `accent` belong at the top of the file, before the first `[table]`.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `theme` | name | `"default"` | `"catppuccin-latte"` | `"default"` (the look of tint2), `"catppuccin-latte"` (light), `"catppuccin-frappe"`, `"catppuccin-macchiato"`, `"catppuccin-mocha"`, or a [theme of your own](#theme-files) |
| `accent` | [colour](#values) | inherited | `"#8caaee"` | The theme's accent: a name such as `"blue"` or a colour. Mauve in the Catppuccin themes |

A theme sets colours and whether it is light, nothing else: the icon theme stays
`panel.icon_theme`. In a light theme, such as Latte, `hover_icon_asb` and `pressed_icon_asb` also
default to darkening (`-10` and `-25`), as brightening would fade dark icons.

### `[palette]`

Each line names a colour: `name = "#rrggbb opacity"`, or another name with an optional opacity.
Names are lowercase letters, digits, `-` and `_`. Changing a **role** changes everything that
uses it:

| Role | In `default` | Used for |
|---|---|---|
| `text` | `#e7e7e7 80` | All text, drawn symbols, the bolt and plug on the drawn battery, symbolic icons, button glyphs |
| `subtext` | `text 55` | Week numbers, labels of further clocks |
| `muted` | `text 40` | The volume icon while muted, and the on-screen display then |
| `dimmed` | `text 35` | Disabled menu entries, days of other months |
| `surface` | `#181818 85` | Fill of the boxes, tooltips, menus and calendar |
| `border` | `#303030 85` | Their border |
| `pressed`, `pressed-border` | `#303030 85`, `#606060 85` | A box while pressed |
| `selected`, `selected-border` | `#404040 85`, `#808080 85` | Current workspace, battery box, calendar header |
| `highlight`, `highlight-border` | `#cfcfcf`, `#e7e7e7` | Under the pointer, at 15 to 70 % |
| `accent` | `#cfcfcf` | What `active` and, in Catppuccin, borders are made of; the volume's sliders; the on-screen display's level |
| `active`, `active-border` | `accent 50`, `highlight-border 50` | The focused window, today |
| `grid` | `#808080 35` | Lines of the calendar, the empty part of the volume's sliders and of the on-screen display's level |
| `good`, `warning`, `critical` | `#008000`, `#ffa500`, `#ff0000` | The battery; `warning` also the microphone in use, and a volume above 100 % on the on-screen display |
| `alert` | `warning` | The sign for a configuration with a mistake |
| `weekend` | `#e78284` | Weekend days |

The Catppuccin themes also have Catppuccin's names: `rosewater`, `flamingo`, `pink`, `mauve`,
`red`, `maroon`, `peach`, `yellow`, `green`, `teal`, `sky`, `sapphire`, `blue`, `lavender`,
`text`, `subtext1`, `subtext0`, `overlay2`, `overlay1`, `overlay0`, `surface2`, `surface1`,
`surface0`, `base`, `mantle`, `crust`. Their colours are those of
[Catppuccin's palette](https://github.com/catppuccin/palette) (MIT,
[licence](../LICENSE.catppuccin)); only Latte's `good` and `warning` are darker than its green
and yellow, which are hard to see on a light bar.

### Theme files

`theme = "mine"` reads `themes/mine.toml` beside the configuration file (usually
`~/.config/specbar/themes/mine.toml`). It may hold `base`, `light`, `accent` and `[palette]` and
nothing else, so a theme from someone else cannot run a command:

```
base = "catppuccin-mocha"   # a built-in theme to start from; "default" without it
light = false               # true for dark text on light surfaces; as in `base` without it
accent = "teal"

[palette]
surface = "#101014 95"
```

The file is at most 64 KiB and 256 names, and saving it applies it like a change of the
configuration. A theme's name is letters, digits, `-` and `_`.

The built-in themes are such files too, in [`themes/`](../themes) of the source (the Debian
package has them in `/usr/share/doc/specbar/examples/themes/`). To start from one, copy it beside
your configuration under a name of your own and change it:

```sh
mkdir -p ~/.config/specbar/themes
cp /usr/share/doc/specbar/examples/themes/catppuccin-latte.toml ~/.config/specbar/themes/mine.toml
```

A built-in name always means the built-in theme: a file called `default.toml` or like another of
them is not read. The copies in `/usr/share` are not read either, so changing them does nothing.

**Adding a theme to specbar** is adding its file, `themes/NAME.toml`, and building: `theme =
"NAME"` then works, and `cargo test` checks that its names resolve and that its text can be read
(`default` excepted). Unlike yours, such a file may have as `base` a built-in theme that has a
base itself. Add it to the `theme` row of the table above.

## Values

**Colours** are `"#rrggbb"`, optionally followed by an opacity in percent: `"#181818 85"`.
Without one the colour is opaque. `"#000000 0"` is fully transparent. Wherever a colour is
accepted, a [name of the palette](#palette) works too, also with an opacity: `"accent 30"`,
which replaces the opacity that the name has.

**Fonts** are a family name and a size in points, at 96 dpi: `"Liberation Sans 10"`. The size
is between 1 and 200. It may be left out (`"Liberation Sans"`): the font then has the default
size of its place, which on the bar [follows `size`](#sizes-that-follow-the-bar). A last word
that is a number is taken for the size, so a family that ends in one needs a size. `monospace`, `sans-serif` and `serif` stand for an installed font of that
kind (DejaVu, else Noto, Liberation or Ubuntu, else any), and are the defaults. If no installed
font has the family name, specbar says so once and uses a monospace font.

**Backgrounds** are referred to by name. `"none"` draws nothing. See
[`[background.NAME]`](#backgroundname).

**Icon adjustments** (`*_asb`) are `[alpha, saturation, brightness]`, as in tint2. Alpha is a
percentage (0 to 100) of the icon's own opacity. Saturation and brightness (-100 to 100) are
added: `[100, 0, 0]` changes nothing, `[50, -100, 0]` gives a half transparent grey icon.

**Time formats** are `strftime` formats such as `"%H:%M"` or `"%a %d %b"`.

## `[panel]`

The bar: on one edge of every monitor, over its full length, with its space reserved.
`position` picks the edge. At the top or bottom the bar is **horizontal**: what is said here as
top to bottom then reads left to right.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `position` | `"left"`, `"right"`, `"top"` or `"bottom"` | `"left"` | `"bottom"` | The edge of the screen |
| `size` | integer, 1 to 1000 | `42` | `48` | Thickness of the bar: its width at the left or right, its height at the top or bottom. Unset sizes on the bar [follow it](#sizes-that-follow-the-bar) |
| `width` | integer, 1 to 1000 | `42` | `48` | The old name of `size`, still read. Setting both is an error |
| `items` | list | `["launcher", "taskbar", "tray", "battery", "clock"]` | `["taskbar", "clock"]` | What the bar shows, from top to bottom or left to right: `"launcher"`, `"taskbar"`, `"tray"`, `"battery"`, `"volume"`, [`"microphone-in-use"`](#microphone_in_use), [`"workspaces"`](#workspaces), `"clock"`, `"brightness"`, `"keep-awake"`, [`"keyboard-layout"`](#keyboard_layout), [`"media"`](#media), `"button:NAME"` for a box of [buttons](#buttonname), `"script:NAME"` for a [script](#scriptname) and `"group:NAME"` for a [group](#groupname) of items in one box. The taskbar fills the space the others leave |
| `padding` | `[x, y]`, 0 to 1000 | `[0, 0]` | `[2, 2]` | Space inside the bar's edges. Here and in every `padding`, `x` is left and right and `y` top and bottom on any edge |
| `spacing` | integer, 0 to 1000 | `2` | `4` | Space between items, and between workspace boxes |
| `background` | background name | `"none"` | `"box"` | Behind the whole bar; `"none"` leaves it transparent |
| `icon_theme` | string | `"Adwaita"` | `"Papirus"` | Icon theme for the whole bar. Its parent themes and `hicolor` are searched too |
| `symbolic_icon_color` | [colour](#values) | `"text"` | `"#ffffff"` | Of [symbolic icons](#icons) on the bar |
| `hover_icon_asb` | adjustment | `[100, 0, 10]` | `[100, 0, 0]` | Added to an icon under the pointer |
| `pressed_icon_asb` | adjustment | `[100, 0, 25]` | `[100, -50, 0]` | Added to an icon while a button is down on it |

## `[launcher]`

One icon per application. A left click starts it; its tooltip is the application's name.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `apps` | list of files | `[]` | `["/usr/share/applications/firefox.desktop", "~/.local/share/applications/foot.desktop"]` | Desktop entry files, in this order, and `"button:NAME"` for a [button](#buttonname) among them. A leading `~/` is your home directory. With none there is no launcher box |
| `icon_size` | integer, 1 to 256 | `24` | `32` | Size of the icons; no wider than the bar leaves room for. A wide bar gets several columns |
| `background` | background name | `"box"` | `"none"` | Behind the launcher |
| `icon_background` | background name | `"item"` | `"none"` | Behind each icon, with its hover and pressed colours |
| `padding` | `[x, y]`, 0 to 1000 | `[5, 5]` | `[2, 4]` | Space inside the background's border |
| `spacing` | integer, 0 to 1000 | `1` | `4` | Space between icons |
| `icon_asb` | adjustment | `[100, 0, 0]` | `[100, -100, 0]` | Added to every launcher icon |
| `terminal` | list of strings | `["x-terminal-emulator", "-e"]` | `["foot"]` | Put before the command of an entry with `Terminal=true` |

An entry is left out, with a message, if its file cannot be read, it is `Hidden`, it is not an
application, it has no usable `Exec` line, or its `TryExec` program is not installed. `Exec` is
run directly, not through a shell. D-Bus activation is not used.

## `[button.NAME]`

A button of your own: an icon or a glyph, and a command, or the
[application menu](#app_menu). No `.desktop` file is needed. A button
looks and behaves like a launcher icon, with the size, spacing, padding and backgrounds of
[`[launcher]`](#launcher). `NAME` is made of letters, digits, `-` and `_`.

It appears where it is named:

- `"button:NAME"` in `panel.items` is a box with that button, anywhere in the bar.
  `"button:A,B"` is one box with both; several such entries are several boxes.
- `"button:NAME"` (or `"button:A,B"`) in `launcher.apps` puts it among the launcher's icons.

```toml
[panel]
items = ["launcher", "taskbar", "button:screenshot", "tray", "clock"]

[launcher]
apps = ["button:start", "/usr/share/applications/firefox.desktop"]

[button.start]
glyph = "\uEB94"
command = "fuzzel"
tooltip = "Start menu"

[button.screenshot]
glyph = "\U000F027C"
command = "grim ~/screenshot.png"
```

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `icon` | theme name or path | required | `"camera-photo"` | The picture: an icon of `panel.icon_theme` or a PNG or SVG file. Give this or `glyph` |
| `glyph` | up to 8 characters | required | `"?"` | The picture as text. Give this or `icon` |
| `font` | [font](#values) | `"monospace"` | `"Symbols Nerd Font Mono 16"` | Font of the glyph. 20 points [without a size](#sizes-that-follow-the-bar) |
| `color` | [colour](#values) | `"text"` | `"#ffa500"` | Of the glyph |
| `command` | string | required | `"fuzzel"` | Run on a left click. Give this or `menu` |
| `menu` | `"apps"` | required | `"apps"` | A left click opens the [application menu](#app_menu) instead of running a command |
| `middle_command` | string | `""` | `"foot"` | Run on a middle click |
| `right_command` | string | `""` | `"foot"` | Run on a right click |
| `scroll_up_command` | string | `""` | `"light -A 5"` | Run for each notch of the wheel up |
| `scroll_down_command` | string | `""` | `"light -U 5"` | Run for each notch of the wheel down |
| `tooltip` | string | `""` | `"Start menu"` | The text of its tooltip |

Commands are run by `sh -c` and on their own. A program started by a click gets an activation
token, so that its window gets the focus; the wheel cannot give one. Characters from the icon
sets of a [Nerd Font](https://www.nerdfonts.com/) need such a font to be installed; a button has
no drawn substitute.

## `[script.NAME]`

What a command of yours says, on the bar: put `"script:NAME"` in `panel.items`. specbar runs it
**once**, however many monitors show it, and only while some bar does.

```toml
[panel]
items = ["launcher", "taskbar", "script:cpu", "script:memory", "script:temp", "clock"]

[script.cpu]
exec = "~/.config/specbar/scripts/cpu.sh"   # keeps running: one line for each update
glyph = "C"

[script.memory]
exec = "~/.config/specbar/scripts/memory.sh"
interval = 10                               # run every 10 seconds

[script.temp]
exec = "~/.config/specbar/scripts/temperature.sh"
interval = 10
```

[examples/scripts](../examples/scripts) has these three (processor, memory, temperature), in
plain `sh` with nothing else needed. Copy them and make them yours. The [weather](#the-weather)
is a further one there. **Copy the folder `translations` along with a script**, into the same
directory: without it the copy [speaks English](#a-script-and-the-bars-language).

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `exec` | string | required | `"date +%H"` | The command, run by `sh -c`, so `~` and `$HOME` work |
| `translations` | path | `""` | `"~/bin/backup-words"` | The folder of its [translations](#a-script-and-the-bars-language). `""`: the folder `translations` beside the script |
| `interval` | seconds, 0 to 86400 | `0` | `10` | Run it this long after the last run ended. `0`: start it once and keep it running; each line it prints is an update |
| `timeout` | seconds, 1 to 3600 | `10` | `30` | A run that takes longer is killed. Only with an `interval` |
| `background` | background name | `"box"` | `"none"` | Of the item |
| `padding` | `[x, y]`, 0 to 1000 | `[1, 1]` | `[2, 2]` | Space inside the border |
| `font` | font | `"monospace"` | `"Noto Sans 8"` | Of the text. 9 points [without a size](#sizes-that-follow-the-bar) |
| `color` | [colour](#values) | `"text"` | `"accent"` | Of the text, the glyph and a symbolic icon |
| `icon` | string | `""` | `"utilities-system-monitor"` | A theme name or a path, shown before the text |
| `icon_size` | integer, 1 to 256 | `20` | `24` | Of the icon |
| `glyph` | up to 8 characters | `""` | `"\uF0E4"` | A character used as the icon |
| `glyphs` | list of glyphs | `[]` | `["_", "-", "^"]` | From low to high `percentage`, in place of `glyph` |
| `glyph_font` | font | `"monospace"` | `"Symbols Nerd Font 14"` | Of `glyph` and `glyphs`. 15 points [without a size](#sizes-that-follow-the-bar) |
| `max_lines` | integer, 1 to 8 | `3` | `2` | Lines of text in a vertical bar |
| `max_length` | characters, 1 to 256 | `40` | `20` | Of the text in a horizontal bar |
| `tooltip` | string | `""` | `"Processor"` | Where the output gives none |
| `states` | table of class to [colour](#values) | `{}` | `{ high = "critical" }` | Colours for classes, besides `good`, `warning`, `critical`, `stale` (faint, for a value that is old) and `dimmed` (for text of less weight, also the footer of a [panel](#a-panel-on-a-click)) |
| `command` | string | `""` | `"foot htop"` | Left click, run by `sh -c`. Without it, a left click opens the output's [panel](#a-panel-on-a-click), if it has one |
| `middle_command` | string | `""` | `"true"` | Middle click |
| `right_command` | string | `""` | `"true"` | Right click |
| `scroll_up_command` | string | `""` | `"true"` | One notch up |
| `scroll_down_command` | string | `""` | `"true"` | One notch down |

Give a script an `icon`, or `glyph` and `glyphs`, not both. After a click or a notch that runs a
command, a script with an `interval` runs again a moment later.

### What a script prints

**Plain text.** With an `interval`, the first line of a run is the text, the second the tooltip
and the third a class. A script that keeps running prints one line of text for each update.

**JSON**, one object on one line, as for a custom module of waybar. Every field is optional:

```json
{"text": "42 %", "tooltip": "Processor", "class": "warning", "percentage": 42, "icon": "cpu"}
```

| Field | Meaning |
|---|---|
| `text` | Shown on the bar; `\n` starts a new line |
| `tooltip` | Shown beside the bar |
| `class` | A string or a list. The last class that is in `states`, or is `good`, `warning`, `critical` or `stale`, sets the colour |
| `percentage` | 0 to 100, picks among `glyphs` |
| `icon` | specbar's own: a theme name or a path, in place of `icon` and `glyph` |
| `glyph` | specbar's own: up to 8 characters used as the icon, in place of the table's `icon`, `glyph` and `glyphs`. An `icon` in the output wins over it |
| `panel` | specbar's own: what a left click shows, see [below](#a-panel-on-a-click) |

Other fields of waybar, such as `alt`, are ignored. Pango markup (`<b>`, `<span …>`) is removed.
`return-type`, `format` and `format-icons` of waybar have no counterpart: the form of each line
decides how it is read, and the script formats its text.

A line, and all of one run's output, is read up to 16 KiB. A longer line of a script that keeps
running is passed over.

### A panel on a click

With `panel` in its JSON a script hands over a small table, which a left click on its item opens
beside the bar, if the script's table has no `command`. A second click, a click elsewhere or
<kbd>Esc</kbd> closes it. New output updates an open panel, and it closes when the output has
none any more.

```json
{"text": "disks", "panel": {
  "title": "Disks",
  "rows": [
    ["/",     {"text": "91 %", "align": "right", "class": "critical"}],
    ["/home", {"text": "40 %", "align": "right"}],
    [],
    [{"text": "checked every five minutes", "align": "center", "class": "dimmed"}]
  ],
  "footer": "from df"
}}
```

(Spread over lines to be read here; a script prints it on one.)

| Member | Value | At most |
|---|---|---|
| `title` | A string, centred at the top | 64 characters |
| `rows` | A list of rows; a row is a list of cells | 32 rows of 8 cells |
| `footer` | A string, small print at the bottom; `\n` starts a new line | 256 characters, 4 lines |
| `version` | `1`, or left out. A panel of another version is ignored | |

A **cell** is a string, a number or an object:

| Member | Value |
|---|---|
| `text` | A string or a number, up to 64 characters |
| `glyph` | Up to 8 characters that stand for a picture, before the text, in the family of `glyph_font`. A glyph without a text is drawn larger |
| `class` | A colour of the script's `states`, also `good`, `warning`, `critical`, `stale`, or `dimmed` for text of less weight |
| `align` | `"left"` (default), `"center"` or `"right"` |
| `large` | `true` for a larger cell |

- An **empty row** draws a line and starts a new block, whose columns are its own. In a block,
  columns are as wide as their widest cell, and share what room is left.
- A row of **one cell** spans the panel.
- Text is cleaned as the item's is, and cut with `…` where it does not fit; the panel is at most
  about 480 pixels wide. Rows that do not fit beside the bar are left out, the footer stays.
- What is not as described is left out. It never affects the item on the bar.
- The panel has the background, padding, font and colours of [`[menu]`](#menu), so it follows
  the theme. Nothing in it can be clicked.

### How it is shown

- In a **vertical** bar the picture is above the text. The text is broken at spaces into at most
  `max_lines` lines; what does not fit is cut and marked with `…`. A bar 42 px thick holds about
  five characters of the default font in a line, so keep it short: `42%`, `51°C`.
- In a **horizontal** bar the text is one line beside the picture, cut after `max_length`.
- A script that prints nothing and has no picture takes no room.
- A run that **fails** (a status other than 0, a time-out) keeps the last text, dimmed, or `!`
  if there is none; the tooltip says why. A script without an `interval` that ends is started
  again after 1 second, then 2, 4 and so on up to 60.
- A script that prints in a flood is read at most ten times a second.
- Each script runs in a process group of its own, which specbar kills when the script's item
  goes, its table changes, a run ends, or specbar itself ends, however it ends. A program that
  leaves the group (`setsid`) is on its own.

### A script and the bar's language

A script is told the [language](#language) of the bar in `SPECBAR_LANG`, such as `en` or `de`,
and in a translation the short day names (`SPECBAR_DAYS`) and which plural form each number takes
(`SPECBAR_PLURAL`).

Its **words** it brings itself, in a folder `translations` beside the script file, with `de.toml`,
`fr.toml` and so on:

```
~/bin/backup/backup.sh
~/bin/backup/translations/de.toml
~/bin/backup/translations/fr.toml
```

The bar reads the file of the language and hands each text to the script in a variable
`SPECBAR_TR_NAME`. Scripts in one directory share the folder. The script has its English words
itself, so it works by hand as before. [Writing such a script](translating.md#translations-for-scripts)
has a complete example.

**Which file is the script** is read from `exec`, without running anything:

- Leading `NAME=value` words are skipped, also after `env`.
- A plain interpreter is skipped: `sh`, `bash`, `dash`, `zsh`, `ksh`, `fish`, `python`,
  `python3`, `perl`, `ruby`, `lua` or `node`, by name or full path, without options.
- The next word is the script if it starts with `/` or `~/`. Quotes and backslashes count as in
  the shell.
- There is **none** for a name found in `PATH` or a relative path, for a path with a variable or a
  pattern (`$HOME/x.sh`, `*.sh`), and for a command with `|`, `&`, `;`, `<`, `>`, `(` or `)`
  outside quotes.

The folder is looked for beside the file as `exec` names it. If there is none and that file is a
symbolic link, beside the file it leads to. Where this does not fit, name the folder yourself
with `translations`; a `~` is your home directory, and a relative path starts at the directory of
the configuration file.

The script's language is chosen like the bar's, among the languages that specbar **or** the folder
has. So a script with a `cs.toml` speaks Czech in a Czech session, while the bar, which has no
Czech, stays English; `SPECBAR_LANG`, `SPECBAR_PLURAL` and `SPECBAR_DAYS` are then the script's.

A change of `language`, of the folder or of a file in it starts a script again if its words
differ. The weather script then answers from what it has kept and asks the service nothing new.

### The weather

[examples/scripts/weather.sh](../examples/scripts/weather.sh) shows a symbol and the
temperature of a place; the tooltip has the weather in words, the felt temperature, wind,
humidity, chance of rain, sunrise and sunset and the next three days. A click opens a
[panel](#a-panel-on-a-click): the weather of now, the next five hours, and today and the four
days after with their symbol, lowest and highest temperature and chance of rain. specbar itself never goes
online: only this script does, and only if you set it up. It needs `curl` and `jq`, and a
[Nerd Font](https://www.nerdfonts.com/) for its symbols.

Copy it (the Debian package has it in `/usr/share/doc/specbar/examples`) and give it the
latitude and longitude of your place:

```toml
[panel]
items = ["launcher", "taskbar", "script:weather", "clock"]

[script.weather]
exec = "~/.config/specbar/scripts/weather.sh 51.48 0.00"   # latitude, longitude: Greenwich
interval = 60
glyph_font = "Symbols Nerd Font Mono 16"
```

With a `command` in this table a left click runs that instead of opening the panel. Earlier
versions of this example had `command = "xdg-open https://open-meteo.com/"`: remove the line to
get the panel.

Settings go before the command, as in
`exec = "TEMPERATURE=F WIND=mph ~/.config/specbar/scripts/weather.sh 40.00 -30.00"`:

| Setting | Values | Default |
|---|---|---|
| `TEMPERATURE` | `C`, `F` | `C` |
| `WIND` | `kmh`, `ms`, `mph` | `kmh` |
| `SYMBOLS` | `nerd`; `unicode` for Unicode's symbols, where there is no Nerd Font | `nerd` |

**What is sent.** The coordinates and the units go to
[Open-Meteo](https://open-meteo.com/), which therefore also sees your internet address; its
[terms](https://open-meteo.com/en/terms) say that its logs may hold both, for up to 90 days.
Rounded coordinates are enough, and the script rounds them to two decimals (about 1 km) in any
case; one decimal (about 10 km) does too. The place is never guessed: without coordinates the
item shows `?` and nothing is sent.

<img src="images/weather.png" width="330" alt="a partly cloudy symbol and 21° above the clock, with the tooltip: weather in words, felt temperature, wind, humidity, chance of rain, sunrise, sunset, three further days and the source">
<img src="images/forecast.png" width="330" alt="the forecast panel beside the weather: 21 °C partly cloudy, five hours with symbol, temperature and chance of rain, and five days with lowest and highest temperature">

The pictures' weather is made up.

**How often.** At most once in 15 minutes, also across restarts of the bar; the `interval` of
60 only sets how soon a run notices that it is time. An attempt that never reached the service,
for want of a network, is repeated after 2 minutes. The last answer is kept in
`~/.cache/specbar` (or `$XDG_CACHE_HOME/specbar`). Without a network it stays on the bar:
dimmed once it is 30 minutes old, and after 3 hours a dimmed `–` takes its place.

**Terms.** The free service is for
[non-commercial use](https://open-meteo.com/en/terms) only, without account or key.
[Weather data by Open-Meteo.com](https://open-meteo.com/), under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) ([sources](https://open-meteo.com/en/licence));
the script rounds the values, and the words and symbols are specbar's. The tooltip and the panel
name the source.

### Notifications, disks and updates

Three more [examples](../examples/scripts); each says in its header how to set it up.
`SYMBOLS=unicode` before the path gives them Unicode's symbols in place of a Nerd Font's.

[notifications.sh](../examples/scripts/notifications.sh), for
[dunst](https://dunst-project.org/) 1.12 or newer (`dunstctl`, and `gdbus` of GLib): a bell, or a
crossed-out one while do not disturb is on, and the number of notifications waiting. It has no
interval: it waits until dunst says that something changed. With another notification daemon it
shows nothing.

```toml
[panel]
items = ["taskbar", "script:notifications", "clock"]

[script.notifications]
exec = "~/.local/bin/notifications.sh"
command = "dunstctl set-paused toggle"    # do not disturb on or off
right_command = "dunstctl history-pop"    # show the last one again
middle_command = "dunstctl close-all"
```

[disk.sh](../examples/scripts/disk.sh) shows nothing until a disk is almost full, then its
percentage in the warning or critical colour; the tooltip has every watched disk. Arguments are
`PATH`, `PATH:WARNING` or `PATH:WARNING:CRITICAL`, in percent; without any, `/` with 90 and 95.
A path that cannot be read shows `?`.

```toml
[script.disk]
exec = "~/.local/bin/disk.sh / /home:80:90"
interval = 300
```

[updates.sh](../examples/scripts/updates.sh) shows how many apt package updates are pending, in
the warning colour if any is for security, with their names in the tooltip; nothing without any.
It only simulates an upgrade from the lists on the disk: no root, nothing refreshed or
downloaded, so the number is as old as your last `apt update`. That takes a moment of processor
time, hence once an hour; after an upgrade the old number stays until the next run, or a click
with `command` as below. Other package managers are not covered.

```toml
[script.updates]
exec = "~/.local/bin/updates.sh"
interval = 3600
timeout = 60
command = "true"    # a click counts again
```

## `[group.NAME]`

Several items in one box. Name the items in the group, and put `"group:NAME"` where the box is to
be, in `panel.items` or in the `items` of a [`[[monitor]]`](#monitor):

```toml
[panel]
items = ["launcher", "taskbar", "group:status"]

[launcher]
apps = ["/usr/share/applications/firefox.desktop"]

[group.status]
items = ["tray", "volume", "battery", "clock"]
```

![The end of a vertical bar: a button, tray icons, battery, volume and clock in one box, the volume marked under the pointer, with its tooltip](images/group.png)

A name is letters, digits, `-` and `_`. A group holds any item, also `"button:NAME"` and
`"script:NAME"`, but not the taskbar, which fills the bar, and no other group.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `items` | list | required | `["tray", "clock"]` | What is in the box, from top to bottom or left to right, named as in [`panel.items`](#panel) |
| `background` | background name | `"box"` | `"none"` | Behind the group, with its [round corners](#round-corners) |
| `padding` | `[x, y]`, 0 to 1000 | `[1, 1]` | `[2, 4]` | Space inside the background's border. Follows `size` |
| `spacing` | integer, 0 to 1000 | `2` | `6` | Space between items. Follows `size` |

**In a group**, an item has no box of its own, whatever its `background` says (also
`keep_awake.active_background`: keep-awake that is on shows it by its glyph and colour). Its own
`padding` stays and sets the room around it; the group's `padding` and `spacing` come on top. The
boxes inside an item stay: each launcher, button and tray icon and each workspace.

**Clicks, the wheel, tooltips and popups** work as outside a group, on the item under the pointer.
A click in the group's padding or between two items does nothing. The item under the pointer or
pressed is marked with the `hover` and `pressed` colours of the background
[`item`](#backgroundname), which the launcher's icons use too; it has no key of its own. In a
rounded group the mark is rounded. Items with cells are marked cell by cell, as outside a group:
tray icons therefore not at all unless [`tray.icon_background`](#tray) says so.

An item with nothing to show takes no room in a group, the tray without icons included, and a
group with nothing to show is not drawn. A group that is larger than the bar is cut off.

## `[taskbar]`

One icon per window, of all monitors. With the labwc IPC there is one box per workspace,
otherwise one list; see [the README](../README.md#requirements).

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"none"` | The list, or the boxes of the other workspaces |
| `current_background` | background name | `"active"` | `"box"` | The box of the current workspace |
| `padding` | `[x, y]`, 0 to 1000 | `[0, 0]` | `[1, 1]` | Space inside a box's border |
| `spacing` | integer, 0 to 1000 | `1` | `3` | Space between tasks |
| `task_size` | integer, 1 to 256 | `34` | `40` | Length of a task along the bar, and the most its icon can take |
| `task_min_size` | integer, 1 to 256 | `18` | `24` | Tasks shrink down to this; what still does not fit is paged behind `+N` |
| `task_padding` | integer, 0 to 1000 | `4` | `2` | From the left border of a task to its icon; in a horizontal bar from its top border, the icon being centred along the bar. Where the bar is thicker than the icon needs, the icon is in the middle across the bar |
| `task_background` | background name | `"item"` | `"none"` | A window that is neither active nor minimized, and the `+N` cell |
| `active_background` | background name | `"task-active"` | `"active"` | The focused window |
| `minimized_background` | background name | `"item"` | `"box"` | A minimized window |
| `icon_asb` | adjustment | `[90, 0, 0]` | `[100, 0, 0]` | Icon of a window that is neither active nor minimized |
| `active_icon_asb` | adjustment | `[100, 0, 0]` | `[100, 0, 5]` | Icon of the focused window |
| `minimized_icon_asb` | adjustment | `[35, 0, 0]` | `[50, -100, 0]` | Icon of a minimized window |
| `mouse_left` | action | `"toggle_iconify"` | `"toggle"` | Left click on a task |
| `mouse_middle` | action | `"close"` | `"none"` | Middle click |
| `mouse_right` | action | `"maximize_restore"` | `"close"` | Right click |
| `mouse_scroll_up` | action | `"toggle"` | `"none"` | One notch of the wheel up |
| `mouse_scroll_down` | action | `"iconify"` | `"none"` | One notch of the wheel down |

### Mouse actions

| Action | Effect on the task's window |
|---|---|
| `"none"` | Nothing |
| `"close"` | Close it |
| `"toggle"` | Show and focus it |
| `"iconify"` | Minimize it |
| `"toggle_iconify"` | Minimize it if it is focused, else show and focus it |
| `"maximize_restore"` | Maximize it, or restore it |

In the box of another workspace, every action except `"close"` and `"none"` switches to that
workspace first, and `"toggle_iconify"` then only shows the window.

These clicks cannot be changed:

- Left click on the free space of a workspace's box: switch to that workspace.
- Left click on `+N`: focus the first window of the next page, which turns to it.
- Left click on a launcher icon: start the application. On the clock: run `clock.command`.
- On the volume: see [`[volume]`](#volume). On the microphone in use: see
  [`[microphone_in_use]`](#microphone_in_use). On a button: its commands.

Right and middle clicks elsewhere do nothing.

## `[tray]`

The icons of applications that run in the background, sorted by title, the same on every bar.
specbar speaks StatusNotifierItem over the session bus; icons of the old X11 tray protocol do not
appear. It hosts the tray itself, and shares it with another one such as waybar's. An item that
says it is passive is hidden. With no items the box stays, empty, as in tint2; without a session
bus there is no tray at all.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"none"` | Behind the tray |
| `icon_background` | background name | `"none"` | `"item"` | Behind each icon, with its hover and pressed colours |
| `padding` | `[x, y]`, 0 to 1000 | `[5, 5]` | `[2, 4]` | Space inside the background's border |
| `spacing` | integer, 0 to 1000 | `1` | `4` | Space between icons |
| `icon_size` | integer, 1 to 256 | `24` | `22` | Size of the icons; no wider than the bar leaves room for. A wide bar gets several columns |
| `icon_asb` | adjustment | `[100, 0, 0]` | `[100, -100, 0]` | Added to every tray icon |

What the mouse does:

- **Left click:** asks the application to activate, usually to show its window. An item that is
  only a menu, or cannot be activated, shows its menu instead.
- **Middle click:** the application's secondary action, if it has one.
- **Right click:** the application's menu, drawn by specbar (see [`[menu]`](#menu)). An item
  without one is asked to show its own.
- **Wheel:** passed to the application, one step per notch, down is positive.

The icon comes from the item: a name in its own icon directory or in `panel.icon_theme`, or else
the pixels it sends. An item that asks for attention shows its attention icon.

## `[menu]`

The menus of tray icons, with their submenus, separators, check and radio marks and icons. A
submenu opens when the pointer rests on its entry, or on a click. A click elsewhere closes the
menu; a press on the bar only closes it. A menu higher than the screen scrolls with the wheel or
its arrows.

<kbd>Esc</kbd> closes the innermost submenu, then the menu. While a menu is open it has the
keyboard, so that other keys do nothing; afterwards the keyboard goes back to the topmost window.
Without a menu the bar never takes the keyboard. <kbd>Esc</kbd> is the key in its usual place: a
keyboard layout that puts it elsewhere, such as on Caps Lock, is not followed. Nothing else in a
menu works by keyboard.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"tooltip"` | `"box"` | Behind each menu |
| `item_background` | background name | `"item"` | `"none"` | Behind the entry under the pointer, in its hover colours |
| `padding` | `[x, y]`, 0 to 1000 | `[3, 3]` | `[6, 4]` | Space inside the background's border |
| `font` | [font](#values) | `"sans-serif 10"` | `"Noto Sans 11"` | Font of the entries |
| `color` | [colour](#values) | `"text"` | `"#ffffff"` | Text and marks |
| `disabled_color` | [colour](#values) | `"dimmed"` | `"#888888"` | Disabled entries, and separators |
| `submenu_delay` | milliseconds, 0 to 5000 | `200` | `400` | How long the pointer rests before a submenu opens |

## `[app_menu]`

A menu of the installed applications, opened by a button with `menu = "apps"`. Which button, and
whether it stands in the launcher or in a box of its own, is up to you:

```toml
[panel]
items = ["launcher", "taskbar", "tray", "clock"]

[launcher]
apps = ["button:start"]           # or "button:start" in panel.items

[button.start]
icon = "view-app-grid-symbolic"
menu = "apps"
tooltip = "Applications"

[app_menu]
lock_command = "swaylock -f"
```

It lists the applications of the `.desktop` files in `$XDG_DATA_HOME/applications` (by default
`~/.local/share/applications`) and in the `applications` folder of every directory of
`$XDG_DATA_DIRS`, in the categories Accessories, Development, Education, Games, Graphics,
Internet, Multimedia, Office, Science, Settings, System and Other. Names, generic names and
keywords are in your language where the file has them; the category names and the last entries
are in English. Left out are entries with `NoDisplay` or `Hidden`, those whose `OnlyShowIn` or
`NotShowIn` excludes your desktop (`XDG_CURRENT_DESKTOP`), those whose `TryExec` program is not
installed, and files over 1 MiB. Of two files with the same id the one in the earlier directory
counts, also to hide the other. An application that is installed or removed appears or
disappears while specbar runs. Applications that need a terminal start in `launcher.terminal`.

**Mouse.** A category opens when the pointer rests on it, or on a click; a click on an
application starts it. Long lists scroll with the wheel and their arrows. A click elsewhere or
on the bar closes the menu.

**Keyboard.** Type to search the names, generic names and keywords of all applications: every
word typed must be in one of them, and names that start with it come first. Accents count: `u`
does not find `ü`. At most 200 matches are listed.

| Key | What it does |
|---|---|
| <kbd>↑</kbd> <kbd>↓</kbd> <kbd>PageUp</kbd> <kbd>PageDown</kbd> <kbd>Home</kbd> <kbd>End</kbd> | Move |
| <kbd>Enter</kbd> | Start the application, or open the category |
| <kbd>→</kbd> / <kbd>←</kbd> | Open a category / close it |
| <kbd>Backspace</kbd> / <kbd>Ctrl</kbd>+<kbd>U</kbd> | Delete a letter / all of it |
| <kbd>Esc</kbd> | Close the category, else empty the search, else close the menu |

The letters are those of your keyboard layout, with Shift, AltGr and dead keys. Input methods,
such as those for Chinese or Japanese, do not work in the menu. The menu opens by a click only.

The last entries run your commands with `sh -c`, **at once and without asking**; put a
confirmation into the command if you want one. None is shown by default, and the search does not
find them. The looks are those of [`[menu]`](#menu).

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `width` | 160 to 800 | `280` | `340` | Width of the menu's first level, in pixels |
| `lock_command` | string | `""` | `"swaylock -f"` | The entry Lock |
| `logout_command` | string | `""` | `"labwc --exit"` | The entry Log out |
| `suspend_command` | string | `""` | `"systemctl suspend"` | The entry Suspend |
| `restart_command` | string | `""` | `"systemctl reboot"` | The entry Restart |
| `shutdown_command` | string | `""` | `"systemctl poweroff"` | The entry Shut down |

## `[battery]`

The laptop battery, as one icon that shows level and charge. It comes from
[UPower](https://upower.freedesktop.org/) on the system bus, so nothing is polled. Without a
battery, or without UPower, nothing is shown, not even a gap; specbar asks a UPower that is not
running to start, once, and shows the battery whenever one appears. Batteries of mice and other
devices do not count.

**Several laptop batteries** are shown as one icon: their average level, weighted by capacity (the
plain average if a capacity is unknown). The tooltip then has that total first and a line for each
battery, such as `Battery 1: 80%, discharging`, numbered in the order of UPower's device names.
`warning`, `critical`, `low` and the commands go by the total.

The icon is one of `icons` by level, `charging_icon` while charging, or `plugged_icon` on mains
when neither charging nor full. A discharging battery turns `warning_color` at `warning` percent
and below, `critical_color` at `critical`. The default glyphs are those of a
[Nerd Font](https://www.nerdfonts.com/). The tooltip gives percentage, state and time.

**The drawn battery.** With `icons = []` specbar draws the battery itself, filled to the exact
level; it does the same where no installed font has a glyph. While charging a bolt lies on the
filling, and on mains without charging a plug, in `sign_color`, with a small gap around them. With
`icons = []`, charging and plugged in are drawn too, unless you set `charging_icon` or
`plugged_icon`. A font's glyph is one picture in one colour: `sign_color` does not change it.
On mains at 100 % a battery that is not charging counts as full and has no plug. In a bar 24
thick the signs are a few pixels, and 0 and 5 % look much the same; the tooltip tells.

```toml
[battery]
icons = []
```

**On its side.** With `orientation = "horizontal"` the drawn battery lies down: the cap is on the
right and it fills from left to right, to the nearest pixel. It is twice as wide as high, three
quarters as high as the icon's line, and lower where the bar is too narrow for that. In a vertical
bar it takes the width that is there and less height than the upright one; in a horizontal bar it
takes more length. Bolt and plug lie on it as on the upright one. Here discharging, charging and
plugged in:

![the battery on its side at 34 %, charging with a bolt, and plugged in with a plug](images/battery-horizontal.png)

```toml
[battery]
icons = []
orientation = "horizontal"
```

The key only turns what specbar draws. A glyph is shown as its font has it, so with `icons` it
changes nothing, except for a state whose glyph no installed font has.

**Glyphs of your own.** `icons` takes characters of a font, not names or files of an icon theme.
Give as many as you like, from empty to full: each stands for an equal part of the level, so four
glyphs are for 0 to 24, 25 to 49, 50 to 74 and 75 to 100 %. They are shown while the battery
discharges and when it is full. In the other two states one glyph replaces them:

- `charging_icon` as long as the battery charges,
- `plugged_icon` with the mains connected while the battery neither charges nor is full, for
  instance when a charge limit holds it at 80 %.

These two do not show the level, which the tooltip still tells. To see level and state together,
use the drawn battery.

```toml
[battery]
icons = ["\uF244", "\uF243", "\uF242", "\uF241", "\uF240"] # empty, quarter, half, three quarters, full
charging_icon = "\uF0E7" # a bolt
plugged_icon = "\uF1E6"  # a plug
```

[examples/icons.toml](../examples/icons.toml) is a complete configuration with glyphs of one's
own wherever specbar takes them: battery, volume, microphone, brightness, keep-awake, media
player, buttons and a script.

These are glyphs of Font Awesome, which every Nerd Font has. Such a font only has to be installed;
`font` chooses another one or a size. The
[cheat sheet](https://www.nerdfonts.com/cheat-sheet) lists all with their codes. Write a code of
four digits as `"\uF244"`, one of five as `"\U000F0079"`, with zeros up to eight digits. The
three keys can be mixed: with `icons = []` and only `charging_icon` set, everything but charging
is drawn. If you set `icons` alone, the other two keep their default glyphs.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"active"` | Behind the icon |
| `padding` | `[x, y]`, 0 to 1000 | `[1, 1]` | `[2, 4]` | Space inside the border |
| `font` | [font](#values) | `"monospace"` | `"Symbols Nerd Font Mono 14"` | Font of the icon. 15 points [without a size](#sizes-that-follow-the-bar) |
| `icons` | 0 to 101 glyphs | `["\U000F008E", "\U000F007B", "\U000F007C", "\U000F007D", "\U000F007E", "\U000F007F", "\U000F0080", "\U000F0081", "\U000F0082", "\U000F0079"]` | `["_", "=", "#"]` | From empty to full, for equal steps of the level; `[]` for the drawn battery |
| `charging_icon` | up to 8 characters | `"\U000F0084"` | `"+"` | While charging |
| `plugged_icon` | up to 8 characters | `"\uF1E6"` | `"~"` | On mains, neither charging nor full |
| `color` | [colour](#values) | `"good"` | `"#e7e7e7 80"` | Of the icon |
| `sign_color` | [colour](#values) | `"text"` | `"#ffff00"` | Of the bolt and the plug on the drawn battery |
| `orientation` | `"vertical"` or `"horizontal"` | `"vertical"` | `"horizontal"` | Which way the drawn battery stands: cap on top, or on the right |
| `warning_color` | [colour](#values) | `"warning"` | `"#ffff00"` | Discharging at or below `warning` |
| `critical_color` | [colour](#values) | `"critical"` | `"#ff00ff"` | Discharging at or below `critical` |
| `warning` | percent, 0 to 100 | `10` | `20` | See `warning_color` |
| `critical` | percent, 0 to 100 | `5` | `10` | See `critical_color` |
| `tooltip` | boolean | `true` | `false` | Whether there is a tooltip |
| `low` | percent, 0 to 100 | `10` | `15` | Level of `low_command` |
| `low_command` | string | `'notify-send -u critical "Battery low"'` | `""` | Run when a discharging battery is at `low` or below |
| `ac_connected_command` | string | `'notify-send -u normal "AC connected"'` | `""` | Run when mains power comes |
| `ac_disconnected_command` | string | `'notify-send -u normal "AC disconnected"'` | `""` | Run when mains power goes |
| `command` | string | `""` | `"xfce4-power-manager-settings"` | Run on a left click |

Commands are run by `sh -c`, once per event however many monitors there are; `""` runs nothing.

- `low_command` runs once per discharge: again only after the battery has charged, mains power was
  there, or the level rose 5 points above `low`. A bar that starts with the battery already low
  runs it at once. After a suspend it runs if the level fell to `low` meanwhile.
- The mains commands run on a change only: not when the bar starts, nor when UPower comes back.
- The commands need `"battery"` in `panel.items` and a laptop battery.
  [`[osd]`](#mains-power) can show mains power instead of the two commands for it.

## `[volume]`

The volume of the default output, as one icon, with a [panel](#the-volume-panel) for the
rest. **It is not shown by default:** add `"volume"` to
`panel.items`:

```toml
[panel]
items = ["launcher", "taskbar", "tray", "battery", "volume", "clock"]
```

It talks to PipeWire's PulseAudio server or to PulseAudio over its local socket
(`PULSE_SERVER`, else `$XDG_RUNTIME_DIR/pulse/native`), and is told of changes, so nothing is
polled. Without a server, or without an output, nothing is shown, not even a gap; specbar tries
again, waiting longer each time up to 30 seconds. Servers reached over TCP are not supported,
and `client.conf` is not read.

| Mouse | Effect |
|---|---|
| Wheel over the icon | Volume up or down by `step` per notch, all channels, keeping the balance |
| Middle click | Mute or unmute |
| Left click | Open or close the [panel](#the-volume-panel), or run `command` if one is set |

Scrolling up stops at `max`. A volume that something else set above `max` is not lowered by
scrolling up. The percentage is that of the loudest channel. The tooltip gives the device's name,
the percentage and whether it is muted, and stays while you scroll. The default glyphs are those
of a [Nerd Font](https://www.nerdfonts.com/); where no installed font has one, specbar draws a
speaker with one to three waves, a crossed one while muted, or headphones for bluetooth.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"active"` | Behind the icon |
| `padding` | `[x, y]`, 0 to 1000 | `[1, 1]` | `[2, 4]` | Space inside the border |
| `font` | [font](#values) | `"monospace"` | `"Symbols Nerd Font Mono 14"` | Font of the icon. 20 points [without a size](#sizes-that-follow-the-bar) |
| `icons` | 0 to 101 glyphs | `["\U000F057F", "\U000F0580", "\U000F057E"]` | `["-", "+"]` | From quiet to loud, for equal steps up to 100 % |
| `muted_icon` | up to 8 characters | `"\U000F0581"` | `"x"` | While muted |
| `bluetooth_icon` | up to 8 characters | `"\U000F0970"` | `""` | A bluetooth output that is not muted; `""` for the level's icon |
| `color` | [colour](#values) | `"text"` | `"#008000"` | Of the icon and number |
| `muted_color` | [colour](#values) | `"muted"` | `"#ff0000"` | While muted |
| `step` | percent, 1 to 100 | `5` | `2` | Change per notch of the wheel |
| `max` | percent, 1 to 150 | `100` | `150` | Where scrolling up stops |
| `tooltip` | boolean | `true` | `false` | Whether there is a tooltip |
| `percentage` | boolean | `false` | `true` | Show the number: under the icon, or beside it in a horizontal bar |
| `percentage_font` | [font](#values) | `"monospace"` | `"Ubuntu Mono 7"` | Font of the number. 8 points [without a size](#sizes-that-follow-the-bar) |
| `command` | string | `""` | `"pavucontrol"` | Run on a left click, by `sh -c`, instead of opening the panel |
| `mixer_command` | string | `"pavucontrol"` | `"pwvucontrol"` | Run by "Open mixer" in the panel; `""` leaves the entry out |
| `slider_color` | [colour](#values) | `"accent"` | `"good"` | Of the filled part of the panel's sliders |
| `track_color` | [colour](#values) | `"grid"` | `"#404040"` | Of the rest of them |

A configuration from before the panel that sets `command` keeps running it on a click.
`command = ""`, which used to make the click do nothing, now opens the panel.

### The volume panel

A left click on the icon opens it beside the bar. It has:

- **Output:** a mute button, a slider up to `max` with the percentage, and the output devices.
  The current one is marked; a click on another makes it the default and moves what is playing
  to it.
- **Microphone:** the same for the input devices; what is recording moves along. Monitors of
  outputs are not listed. Without an input device this part is missing.
- **Open mixer:** runs `mixer_command` and closes the panel.

It follows the server while open, also when a device is plugged in or removed. A click elsewhere,
on the icon, or <kbd>Esc</kbd> closes it. More devices than fit are reached by the arrows of the
list or the wheel over it. Only the default devices have a slider; there is no volume for each
program, and no choice of ports (such as speakers or headphone jack of one card).

| Mouse | Effect |
|---|---|
| Press or drag on a slider | Set the volume; the drag goes on outside the panel until release |
| Wheel over a slider's row | Volume up or down by `step` |
| Click on a mute button | Mute or unmute |
| Click on a device | Use it |

| Key | Effect |
|---|---|
| <kbd>←</kbd> <kbd>→</kbd> | Volume down or up by `step` |
| <kbd>Home</kbd> <kbd>End</kbd> | 0 or `max` |
| <kbd>↑</kbd> <kbd>↓</kbd> | Mark the next control |
| <kbd>Enter</kbd> or <kbd>Space</kbd> | Use the marked control |
| <kbd>m</kbd> | Mute or unmute |
| <kbd>Esc</kbd> | Close |

Arrows, <kbd>Home</kbd>, <kbd>End</kbd> and <kbd>m</kbd> act on the part (output or microphone)
where the mark is, at first the output. The panel's fonts and background are those of
[`[menu]`](#menu).

## `[microphone_in_use]`

An icon that is there only while a program records from a microphone. **It is not shown by
default:** add `"microphone-in-use"` to `panel.items`; `"volume"` is not needed for it.

```toml
[panel]
items = ["launcher", "taskbar", "tray", "microphone-in-use", "volume", "clock"]
```

Its tooltip names the programs that record. A left click mutes the microphones they use, and
the icon changes; another click unmutes them. It does not count a paused recording, the level
meters of mixers, or a recording of what an output plays. It only knows of recordings that go
through the sound server: a program that opens the sound card directly is not seen, so its
absence is no proof that nothing listens.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"active"` | Behind the icon |
| `padding` | `[x, y]`, 0 to 1000 | `[1, 1]` | `[2, 4]` | Space inside the border |
| `font` | [font](#values) | `"monospace"` | `"Symbols Nerd Font Mono 14"` | Font of the icon. 20 points [without a size](#sizes-that-follow-the-bar) |
| `icon` | up to 8 characters | `"\U000F036C"` | `"o"` | While recording |
| `muted_icon` | up to 8 characters | `"\U000F036D"` | `"x"` | While the recorded microphones are muted |
| `color` | [colour](#values) | `"warning"` | `"#ff0000"` | Of the icon |
| `muted_color` | [colour](#values) | `"muted"` | `"text 50"` | While muted |
| `tooltip` | boolean | `true` | `false` | Whether there is a tooltip |

## `[brightness]`

The backlight of a laptop's screen, as an icon with the percentage under it. **It is not shown by
default:** add `"brightness"` to `panel.items`:

```toml
[panel]
items = ["launcher", "taskbar", "tray", "brightness", "battery", "clock"]
```

It reads `/sys/class/backlight`, is told of changes (by hotkeys too), and sets the level through
logind (`SetBrightness` of your session), so it needs no root and no helper program. Without a
backlight, as on a desktop computer, nothing is shown, not even a gap; specbar looks when it
starts and when `device` changes. External monitors have none.

| Mouse | Effect |
|---|---|
| Wheel over the icon | Brighter or darker by `step` per notch |
| Left click | Run `command` |

Scrolling down stops at `min`, and never turns the backlight off. A level that something else set
below `min` is not raised by scrolling down. Where no installed font has the glyphs, specbar draws
a sun.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"none"` | Behind the icon |
| `padding` | `[x, y]`, 0 to 1000 | `[1, 1]` | `[2, 4]` | Space inside the border |
| `font` | [font](#values) | `"monospace"` | `"Symbols Nerd Font Mono 14"` | Font of the icon. 20 points [without a size](#sizes-that-follow-the-bar) |
| `icons` | 0 to 101 glyphs | `["\U000F00DE", "\U000F00DF", "\U000F00E0"]` | `["o"]` | From dim to bright, for equal steps |
| `color` | [colour](#values) | `"text"` | `"accent"` | Of the icon and number |
| `step` | percent, 1 to 100 | `5` | `2` | Change per notch of the wheel |
| `min` | percent, 1 to 100 | `5` | `1` | Where scrolling down stops |
| `tooltip` | boolean | `true` | `false` | Whether there is a tooltip |
| `percentage` | boolean | `true` | `false` | The number under the icon |
| `percentage_font` | [font](#values) | `"monospace"` | `"sans-serif 8"` | Font of the number. 8 points [without a size](#sizes-that-follow-the-bar) |
| `device` | string | `""` | `"intel_backlight"` | Which one, of several. `""`: a firmware's before a platform's before a raw one |
| `command` | string | `""` | `"true"` | Left click, run by `sh -c` |

## `[osd]`

An on-screen display: a short popup that appears when the volume, a mute or the screen's
brightness changes, mains power comes or goes, or the keyboard layout is switched, **by your keys
or by another program**, and goes away by itself. With it you need no `swayosd` or `wob` beside
specbar. **It is off by default**, as you may have such a program: two would show the same change
twice.

![The on-screen display at the bottom of the screen](images/osd.png)
![The same when mains power has been connected: a battery with a bolt](images/osd-power.png)
![The same after a switch of the keyboard layout: DE German](images/osd-layout.png)

```toml
[osd]
show = ["volume", "microphone", "brightness", "power", "keyboard-layout"]
```

specbar does not take your keys. Bind them in the compositor to a program that changes the level,
such as `wpctl`, `pactl` or `brightnessctl`; specbar sees the change and shows it. None of the
items need be on the bar.

| `show` | Appears when |
|---|---|
| `"volume"` | The default output's volume or mute changes |
| `"microphone"` | The default input is muted or unmuted; not for its level |
| `"brightness"` | The backlight's level changes (that of [`[brightness]`](#brightness)`.device`) |
| `"power"` | Mains power is connected or disconnected; see [below](#mains-power) |
| `"keyboard-layout"` | The keyboard layout is switched; see [below](#keyboard-layout) |

It does **not** appear for what you do on the bar itself (the wheel or a click on an item, the
volume panel), where the level is in view; at the start; when the file is read again; when the
sound server comes back; or when another device becomes the default. A key that changes nothing,
such as louder at the limit, shows nothing: specbar sees levels, not keys.

A sound device that is new, at login or when headphones are plugged in, is given its stored volume a
moment later. So changes in its first two seconds are not shown, those by your keys included.

A level above 100 % fills the bar, with the part above 100 in the theme's `warning` colour. While
muted, everything is in `muted_color`.

It lies above windows and the bar, takes neither the keyboard nor the pointer (clicks go through)
and reserves no space. There is one for all monitors, and `[[monitor]]` sections have no `[osd]`
of their own. **It is not shown over a lock screen:** the compositor draws that above everything,
so a change made while the screen is locked is not seen. Its sizes do not follow `panel.size`.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `show` | list of `"volume"`, `"microphone"`, `"brightness"`, `"power"`, `"keyboard-layout"` | `[]` | `["volume"]` | What it appears for; `[]` turns it off |
| `position` | `"top"`, `"bottom"`, `"left"`, `"right"` or `"center"` | `"bottom"` | `"top"` | Centred at that edge, or in the middle of the screen |
| `margin` | 0 to 4000 | `60` | `24` | Distance from that edge, or from a bar on it |
| `monitor` | string | `""` | `"HDMI-A-1"` | Name of the output. `""`, and a name that is not there, leave it to the compositor: labwc takes the output with the pointer |
| `timeout` | milliseconds, 100 to 60000 | `1500` | `3000` | How long after the last change it goes away |
| `size` | `[width, height]`, 20 to 2000 | `[280, 44]` | `[360, 56]` | Its size; symbol, bar and spacing follow the height |
| `font` | [font](#values) | `"monospace 11"` | `"sans-serif 14"` | Font of the percentage; 11 points without a size |
| `background` | background name | `"tooltip"` | `"box"` | Behind it |
| `color` | [colour](#values) | `"text"` | `"#ffffff"` | Of the symbol and the number |
| `muted_color` | [colour](#values) | `"muted"` | `"critical"` | Of symbol, number and level while muted |
| `bar_color` | [colour](#values) | `"accent"` | `"good"` | Of the filled part of the level bar |
| `track_color` | [colour](#values) | `"grid"` | `"#404040"` | Of the rest of it |

### Mains power

With `"power"` the display shows the battery that specbar draws, always upright
(`[battery] orientation` is that of the bar), with a bolt while it charges, a plug on mains
otherwise and no sign on battery, then the level bar and the percentage. The battery has the
colours of [`[battery]`](#battery) (`color`, `warning_color`, `critical_color`, `sign_color`);
several batteries are one, as on the bar. specbar waits a quarter of a second for UPower to tell
the rest. A charge that starts later is drawn if the display is still up, which does not make it
stay longer.

It does not appear at the start, when the file is read again, when UPower comes back, when a
battery is added or removed, for a change of level or state alone, or on a machine without a
laptop battery. After a suspend it appears only if mains power is there and was not, or the other
way round.

**The `[battery]` commands tell of the same.** With `"battery"` on the bar, they run as before; to
be told only once, turn the two for mains power off:

```toml
[battery]
ac_connected_command = ""
ac_disconnected_command = ""
```

Without `"battery"` in `panel.items` **no command of `[battery]` runs**, also no warning of a low
battery: the display shows the mains only. `low_command` stays a notification, which does not go
away before it is seen.

### Keyboard layout

With `"keyboard-layout"` the display shows the short and the full name of the layout that has
been switched to, such as `DE  German`; [`names` of `[keyboard_layout]`](#keyboard_layout)
applies, and a long name is cut. It needs that labwc's IPC, as the [item](#keyboard_layout) does;
without it nothing happens.

It does not appear at the start, when the file is read again, when the connection to labwc is
made again, when labwc is configured with other layouts, when a keyboard is plugged in or
unplugged, or for a layout chosen on the bar (click or wheel). If labwc keeps a layout for each
window (`<keyboard><layoutScope>`), it also appears when the focus moves to a window with another
one.

## `[keep_awake]`

A button that stops the session from going idle, so that the screen neither locks nor turns off:
for a film or a talk. **It is not shown by default:** add `"keep-awake"` to `panel.items`:

```toml
[panel]
items = ["launcher", "taskbar", "tray", "keep-awake", "clock"]
```

Left click switches it. While on, the cup is full and orange on a lit box. It stays on through a
reload of the configuration and is **off after specbar starts**, also after a crash. Removing the
button switches it off.

It uses the compositor's idle-inhibit protocol; no program runs. What that reaches:

- Idle daemons that ask the compositor, such as `swayidle` with its `timeout`, wait while it is
  on. Locking on suspend or on closing the lid, and logind's own idle action, are not affected.
- specbar holds the inhibitor on its bars. labwc honours it even while an output is powered off.
  Other compositors may ignore it while no bar is visible.
- While no output is enabled there is no bar and so no inhibitor; it returns with the bar.
- Without the protocol the button is not shown.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"none"` | Behind the button while off |
| `active_background` | background name | `"active"` | `"box"` | While on |
| `padding` | `[x, y]`, 0 to 1000 | `[1, 1]` | `[2, 4]` | Space inside the border |
| `font` | [font](#values) | `"monospace"` | `"Symbols Nerd Font Mono 14"` | Font of the icon. 20 points [without a size](#sizes-that-follow-the-bar) |
| `icon` | up to 8 characters | `"\U000F06CA"` | `"z"` | While off |
| `active_icon` | up to 8 characters | `"\U000F0176"` | `"Z"` | While on |
| `color` | [colour](#values) | `"muted"` | `"text"` | Of the icon while off |
| `active_color` | [colour](#values) | `"warning"` | `"accent"` | While on |
| `tooltip` | boolean | `true` | `false` | Whether there is a tooltip |

## `[keyboard_layout]`

The active keyboard layout, such as `DE`. **It is not shown by default:** add `"keyboard-layout"`
to `panel.items`:

```toml
[panel]
items = ["launcher", "taskbar", "tray", "keyboard-layout", "clock"]
```

Left click selects the next layout; the wheel selects the next (down) or the previous one (up).
The tooltip has the full name. The [on-screen display](#keyboard-layout) can show a switch by
keys, also without this item. The layouts themselves are set in labwc, for example
`XKB_DEFAULT_LAYOUT=eu,de` and `XKB_DEFAULT_OPTIONS=grp:shift_caps_toggle` in
`~/.config/labwc/environment`.

**It needs a labwc with keyboard layouts in its IPC**, that of a fork (see
[README](../README.md#requirements)). Nothing is shown, not even a gap, with one layout, without
a physical keyboard, with an earlier labwc IPC, or with any other compositor.

The short name is the XKB name of the layout in capitals (`EU`, `DE`, `US`; a variant has its
layout's name). labwc tells the full name ("German"), and specbar looks it up in the XKB rules,
`/usr/share/X11/xkb/rules/evdev.xml` and `evdev.extras.xml`, or those of `XKB_CONFIG_ROOT` and
`~/.config/xkb`. A name it does not find is cut to two letters. `names` replaces the short name,
for example to tell two variants of one layout apart. It is wider than a vertical bar beyond four
or five characters.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"none"` | Behind the name |
| `padding` | `[x, y]`, 0 to 1000 | `[1, 3]` | `[2, 4]` | Space inside the border |
| `font` | [font](#values) | `"monospace"` | `"sans-serif 10"` | Font of the name. 9 points [without a size](#sizes-that-follow-the-bar) |
| `color` | [colour](#values) | `"text"` | `"accent"` | Of the name |
| `tooltip` | boolean | `true` | `false` | Whether there is a tooltip |
| `names` | table of layout to up to 8 characters | `{}` | `{ de = "Ger", "English (US)" = "EN" }` | Short names of your own, by XKB name or full name; the full name counts first |

## `[media]`

What a media player plays. **It is not shown by default:** add `"media"` to `panel.items`:

```toml
[panel]
items = ["launcher", "taskbar", "tray", "media", "clock"]
```

A top or bottom bar shows a play or pause symbol and "Title – Artist"; a left or right bar only
the symbol. The tooltip has title, artist, album and the player's name. Left click plays or
pauses; the wheel goes to the next track (down) or the previous one (up). One movement of the
wheel or one swipe is one step: turn again after a short rest for the next. What a player says it
cannot do is not asked of it.

Any player that offers MPRIS over the session bus works: most music and video players and web
browsers. Without one, nothing is shown, not even a gap. With several, the one that is playing is
shown; with none or several playing, the one that started or stopped last. Cover art, the position
in the track and the player's volume are not shown.

`exclude` leaves players out. Name them as the bus does, without `org.mpris.MediaPlayer2.`; an
entry also covers the instances of a player (`firefox` covers `firefox.instance_1_42`). To list
the names of the players that run:

```sh
busctl --user list | grep -o 'org\.mpris\.MediaPlayer2\.[^ ]*'
```

A desktop's browser integration can offer the browser a second time under another name: exclude
one of the two. `playerctld` is never shown, as it only repeats another player, and what
`playerctl shift` chooses is not followed.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"none"` | Behind the item |
| `padding` | `[x, y]`, 0 to 1000 | `[1, 3]` | `[2, 4]` | Space inside the border |
| `font` | [font](#values) | `"monospace"` | `"sans-serif 10"` | Of title and artist. 9 points [without a size](#sizes-that-follow-the-bar) |
| `glyph_font` | [font](#values) | `"monospace"` | `"monospace 12"` | Of the symbol. 15 points [without a size](#sizes-that-follow-the-bar) |
| `color` | [colour](#values) | `"text"` | `"accent"` | While it plays |
| `paused_color` | [colour](#values) | `"subtext"` | `"dimmed"` | While it is paused or stopped |
| `playing_icon` | up to 8 characters | `"\U000F040A"` | `">"` | While it plays; drawn by specbar if no font has it |
| `paused_icon` | up to 8 characters | `"\U000F03E4"` | `"="` | While it is paused or stopped |
| `max_length` | 1 to 256 | `30` | `50` | Characters of title and artist; the rest is cut |
| `tooltip` | boolean | `true` | `false` | Whether there is a tooltip |
| `exclude` | list of names | `[]` | `["firefox"]` | Players that are not shown |

## `[workspaces]`

One cell per workspace, the current one highlighted, without the windows. **It is not shown by
default**, as the taskbar's boxes already show the workspaces: add `"workspaces"` to
`panel.items`. It works with or without the taskbar, and on any compositor that offers
`ext-workspace-v1`; only the marks need the labwc fork.

```toml
[panel]
items = ["launcher", "workspaces", "taskbar", "tray", "battery", "clock"]

[workspaces]
columns = 2
```

<img src="images/indicator.png" width="160" alt="four workspace cells in two columns, three marked as having windows, with the tooltip of the second">

| Mouse | Effect |
|---|---|
| Left click on a cell | Switch to that workspace |
| Wheel over the module | Previous (up) or next (down) workspace, one per notch. It stops at the first and last: no wrapping |

The cells are numbered in the order the compositor gives; every bar shows the same. Without
`rows` and `columns` they follow the bar: one column in a vertical bar, one row in a horizontal
one. With either, cells are filled from left to right, then top to bottom, on every edge.

When the grid does not fit:

- **Across the bar** cells shrink, down to 10 px (in a horizontal bar not below the height of the
  label); then fewer stand side by side, whatever `rows`
  or `columns` says.
- **Along the bar** the module takes at most half of the bar, and less if the other items need
  the room. Cells shrink, down to 10 px or the height of the label; then only the rows (or, in a horizontal bar, columns)
  that fit are shown, the page with the current workspace. The wheel reaches all of them.

A name is shown as one line of at most 32 characters; control characters are dropped, and an
empty name shows the number. With names, cells widen to the widest one, up to 120 px and as far
as the bar allows; what still does not fit is cut off at the end. A vertical bar of 42 px has
room for about four characters. A cell lower than the text shows no label.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"none"` | Behind the module |
| `cell_background` | background name | `"cell"` | `"item"` | Of the other cells, also under the pointer |
| `current_background` | background name | `"active"` | `"task-active"` | Of the current workspace's cell |
| `padding` | `[x, y]`, 0 to 1000 | `[3, 3]` | `[5, 5]` | Space inside the border |
| `spacing` | integer, 0 to 1000 | `1` | `2` | Space between cells |
| `cell_size` | `[width, height]`, 1 to 1000 | `[24, 20]` | `[16, 16]` | Size of a cell on the screen, if there is room |
| `rows` | integer, 0 to 64 | `0` | `2` | Number of rows; `0` for none. Set this or `columns`, not both |
| `columns` | integer, 0 to 64 | `0` | `2` | Number of columns; `0` for none |
| `label` | `"number"`, `"name"` or `"none"` | `"number"` | `"name"` | What a cell says |
| `font` | [font](#values) | `"monospace"` | `"Ubuntu Mono 10"` | Font of the label. 9 points [without a size](#sizes-that-follow-the-bar) |
| `color` | [colour](#values) | `"text"` | `"#ffffff"` | Of the label |
| `tooltip` | boolean | `true` | `false` | The workspace's name, or "Workspace N" without one |
| `mark_occupied` | boolean | `false` | `true` | A small mark on workspaces that have windows. **Needs the [labwc fork](../README.md#requirements)**; without its IPC there is no mark. Windows shown on all workspaces do not count |
| `mark_color` | [colour](#values) | `"text"` | `"#008000"` | Of the mark |

## `[tooltip]`

Shown beside the bar for tasks (the window's title), launcher icons (the application's name),
your buttons (their `tooltip`), workspace cells (the name), tray icons (the title and description the application gives, without markup), the clock (see
`clock.tooltip`) and `+N` (the titles of the windows not shown). Needs
`xdg_wm_base` from the compositor.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"tooltip"` | `"box"` | Behind the text |
| `padding` | `[x, y]`, 0 to 1000 | `[3, 3]` | `[6, 4]` | Space inside the border |
| `font` | font | `"sans-serif 10"` | `"Noto Sans 11"` | Font of the text |
| `color` | colour | `"text"` | `"#ffffff"` | Colour of the text |
| `show_delay` | milliseconds, 0 to 60000 | `0` | `400` | Before the first tooltip appears |
| `hide_delay` | milliseconds, 0 to 60000 | `0` | `200` | Before it goes once the pointer has left |

## `[clock]`

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"box"` | `"none"` | Behind the clock |
| `padding` | `[x, y]`, 0 to 1000 | `[1, 1]` | `[2, 4]` | Space inside the border |
| `spacing` | integer, 0 to 1000 | `0` | `2` | Space between lines |
| `color` | colour | `"text"` | `"#ffcc00"` | Colour of the text, and of `+N` |
| `command` | string | `"calendar"` | `"gsimplecal"` | What a left click does: `"calendar"` opens the built-in [calendar](#calendar) with one month, `"calendar:3"` with three, `"calendar:12"` with a year, `""` does nothing, anything else is run by `sh -c` |
| `middle_command` | string | `"calendar:3"` | `""` | The same for a middle click |
| `right_command` | string | `"calendar:12"` | `"gsimplecal"` | The same for a right click |
| `timezone` | time zone | `""` | `"America/New_York"` | Of the clock, its tooltip and the calendar. See [time zones](#time-zones) |
| `tooltip_timezone` | time zone | `""` | `"Asia/Tokyo"` | Of the tooltip; `""` for `timezone` |
| `locale` | locale | `""` | `"de_DE"` | Language of month and day names (`%a %A %b %B`) on the clock, in its tooltip and in the calendar. `""` for that of the [bar's language](#language): English names on the clock of an English bar |
| `tooltip` | time format | `"%Y-%m-%d %H:%M:%S"` | `"%A %d %B"` | Its tooltip; `""` for none |
| `lines` | 1 to 4 lines | `[{ format = "%d %b", font = "monospace" }, { format = "%H:%M", font = "monospace" }]` | `[{ format = "%H:%M", font = "DejaVu Sans Mono 11" }]` | What the clock of a vertical bar shows. `+N` uses the first line's font, on every edge |
| `horizontal_lines` | 1 to 4 lines | `[{ format = "%d %b  %H:%M", font = "monospace" }]` | `[{ format = "%H:%M", font = "monospace 9" }, { format = "%a %d", font = "monospace 8" }]` | What the clock of a horizontal bar shows: one line by default; give two to stack them. Written like `lines` |

In a horizontal bar the clock, battery and volume are as wide as their text, with a few pixels of
room at each end besides their padding.

The clock wakes once a minute, or once a second while a format with seconds is shown.

## `[[clock.lines]]`

The same lines can be written one table each. `format` and `font` are required.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `format` | time format | required | `"%H:%M"` | The text of the line |
| `font` | font | required | `"Ubuntu Mono 10"` | Its font |
| `timezone` | time zone | `""` | `"Asia/Tokyo"` | Of this line; `""` for `clock.timezone` |

```toml
[[clock.lines]]
format = "%a %d"
font = "Liberation Sans 8"

[[clock.lines]]
format = "%H:%M"
font = "Liberation Sans 10"
```

## `[calendar]`

A left click on the clock opens a month beside the bar, a middle click three months (the one
before, this one and the next) and a right click January to December of this year, as
[`clock.command`](#clock), `middle_command` and `right_command` say by default. Today is marked,
weekends have a colour, and the column at the left of a month has the week numbers. It closes on
Escape, on a click elsewhere (not in Wayfire) or on the same button on the clock again; another
button of the clock changes the view.

- The arrows and the wheel move by one month, in the view of a year by one year; a click on the
  title goes back to today.
- Keys: Left or Page Up and Right or Page Down do as the arrows, Up and Down move by a year, Home
  goes back to today.
- With several months each shows its own days only, and the further clocks are below all of them,
  once.
- A click on a day copies its date (`date_format`) to the clipboard; the title shows the text for
  a moment. specbar holds the clipboard, so the date can be pasted until something else is copied
  or specbar ends; a clipboard manager keeps it longer.

Several months are never larger than the room that the bar leaves of its screen. A year takes 4,
3, 6 or 2 columns, whichever fits first. Where none does, the week numbers go, then the text gets
smaller (down to 6 points), then the weekday names shorter. On a screen too small even for that a
right click shows three months, on top of each other if need be, and at last one, as a left click
does. One month is always as large as configured.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `background` | background name | `"tooltip"` | `"box"` | Behind the calendar |
| `padding` | `[x, y]`, 0 to 1000 | `[6, 6]` | `[4, 4]` | Space inside the border |
| `font` | font | `"monospace 10"` | `"Ubuntu Mono 11"` | Days, week numbers and further clocks |
| `header_font` | font | `"monospace 10"` | `"Ubuntu Mono 11"` | Month and year |
| `weekday_font` | font | `"monospace 10"` | `"Ubuntu Mono 9"` | The row of weekday names |
| `color` | colour | `"text"` | `"#ffffff"` | Text |
| `dimmed_color` | colour | `"dimmed"` | `"#808080"` | Days of the neighbouring months |
| `weekend` | list of days | `["saturday", "sunday"]` | `["friday", "saturday"]` | Which days are the weekend; English names in lower case |
| `weekend_color` | colour | `"weekend"` | `"#ff0000"` | Weekend days and their names |
| `week_color` | colour | `"subtext"` | `"#808080"` | Week numbers, and the labels of further clocks |
| `header_background` | background name | `"active"` | `"none"` | Behind the title and arrows |
| `label_background` | background name | `"active"` | `"none"` | Behind weekday names and week numbers |
| `today_background` | background name | `"task-active"` | `"box"` | The mark of today |
| `hover_background` | background name | `"item"` | `"none"` | Behind what the pointer is on, and of the day just copied |
| `grid` | boolean | `true` | `false` | Lines between the cells |
| `grid_color` | colour | `"grid"` | `"#404040"` | Of the lines |
| `week_numbers` | string | `"iso"` | `"off"` | `"iso"`, `"us"`, `"first-full-week"` or `"off"`, see [week numbers](#week-numbers) |
| `first_weekday` | string | `"auto"` | `"sunday"` | First column: `"auto"` for the locale's, or an English day name in lower case |
| `weekdays` | string | `"short"` | `"single"` | Weekday names: `"short"` (Mo), `"single"` (M), `"long"` (Montag) or `"none"` |
| `date_format` | time format | `"%Y-%m-%d"` | `"%d.%m.%Y"` | What a click on a day copies |
| `locale` | locale | `""` | `"de_DE"` | Of the calendar; `""` for `clock.locale`, or else as [`language`](#language) says |
| `timezone` | time zone | `""` | `"Europe/Berlin"` | Which day is today; `""` for `clock.timezone` |
| `clocks` | up to 8 clocks | `[]` | `[{ label = "Tokyo", timezone = "Asia/Tokyo" }]` | [Further clocks](#calendarclocks) below the month |

## `[[calendar.clocks]]`

Further clocks below the month. They run only while the calendar is open.

```toml
[[calendar.clocks]]
label = "New York"
timezone = "America/New_York"

[[calendar.clocks]]
label = "Here"
timezone = "local"
format = "%b %-d %H:%M:%S"
```

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `label` | string | `""` | `"Tokyo"` | Shown at the left |
| `timezone` | time zone | `""` | `"Asia/Tokyo"` | `""` for the calendar's |
| `format` | time format | `"%H:%M"` | `"%a %H:%M"` | Shown at the right |

### Week numbers

The column shows, for each row, the number of the week that holds most of the row's days. That
matters when `first_weekday` differs from the day on which the numbering's weeks start.

| `week_numbers` | Weeks start on | Week 1 |
|---|---|---|
| `"iso"` | Monday | holds the first Thursday of the year (ISO 8601) |
| `"us"` | Sunday | holds 1 January |
| `"first-full-week"` | the calendar's first day | is the first whole week of the year; the days before it are week 0, as with `%U` and `%W` |

### Time zones

A time zone is a name of the tz database such as `"Europe/Berlin"`, read from
`/usr/share/zoneinfo` (or `$TZDIR`). `"local"` is the system's zone, and `""` inherits as the
table of the key says; with nothing set, everything is in the system's zone, which is that of
`TZ` or else of `/etc/localtime`. Changes of `/etc/localtime` are followed. An unknown name is
an error; without a tz database only `"UTC"` and `"local"` can be named.

### Locales

A locale is named as glibc does: `"de_DE"`, `"en_GB"`, `"C"`; a codeset such as `.UTF-8` is
ignored. The names come with specbar, so the locale need not be installed. Only `%a %A %b %B %h`
are translated; `%c`, `%x`, `%X` and `%p` stay English. Which names a clock or calendar without
a `locale` has is said under [Language](#language).

## `[background.NAME]`

A background is a fill and a border, in three pointer states: normal, **hover** (the pointer is
over the item) and **pressed** (a button is down on it). `hover` takes what it does not set from
the normal state, and `pressed` takes it from `hover`. Only things that can be clicked change:
launcher icons, tasks, `+N`, workspace boxes and cells, and the clock.

| Key | Type | Default | Example | Meaning |
|---|---|---|---|---|
| `fill` | colour | `"#000000 0"` | `"#202830 90"` | Fill |
| `border` | colour | `"#000000 0"` | `"#808080"` | Border |
| `border_width` | integer, 0 to 100 | `1` | `0` | Width of the border in every state |
| `radius` | integer, 0 to 100 | `0` | `8` | [Round corners](#round-corners): their radius in logical pixels, in every state |
| `hover.fill` | colour | inherited | `"#cfcfcf 30"` | Fill under the pointer |
| `hover.border` | colour | inherited | `"#e7e7e7 30"` | Border under the pointer |
| `pressed.fill` | colour | inherited | `"#cfcfcf 70"` | Fill while pressed |
| `pressed.border` | colour | inherited | `"#e7e7e7 70"` | Border while pressed |

`hover` and `pressed` can also be written inline: `hover = { fill = "#ffffff 20" }`.

You can name backgrounds of your own and use the names in the keys above. A table with the name
of a built-in background **replaces it entirely**: keys you leave out are transparent, not the
built-in colours. These are the built-in ones, in the [roles](#palette) of the theme:

<!-- defaults -->
```toml
[background.box] # launcher, clock, task list, boxes of other workspaces
fill = "surface"
border = "border"
pressed = { fill = "pressed", border = "pressed-border" }

[background.active] # the box of the current workspace
fill = "selected"
border = "selected-border"

[background.task-active] # the focused window
fill = "active"
border = "active-border"

[background.item] # launcher icons and other tasks: visible only under the pointer
fill = "highlight 0"
border = "highlight-border 0"
hover = { fill = "highlight 30", border = "highlight-border 30" }
pressed = { fill = "highlight 70", border = "highlight-border 70" }

[background.cell] # the other cells of the workspace indicator
fill = "highlight 0"
border = "highlight-border 15"
hover = { fill = "highlight 15", border = "highlight-border 30" }
pressed = { fill = "highlight 70", border = "highlight-border 70" }

[background.tooltip]
fill = "surface"
border = "border"
```

### Round corners

`radius` rounds the four corners of a background, wherever it is used: boxes, cells, the bar
itself, tooltips, menus, the calendar, panels and the on-screen display. Border and fill follow
the same curve. Where the radius is larger than half a box, the box gets round ends. The default,
`0`, is square.

A table with the name of a built-in background replaces it entirely, so give it its colours too.
These are the built-in ones with round corners:

<img src="images/rounded.png" width="800" alt="a bar along the top with round boxes, task cells and clock, and the calendar below it, with round corners and a round mark of today">

```toml
[panel]
position = "top"
background = "bar"

[background.bar] # behind the whole bar, under a name of our own
fill = "surface"
border = "border"
radius = 12

[background.box]
fill = "surface"
border = "border"
radius = 8
pressed = { fill = "pressed", border = "pressed-border" }

[background.active] # the current workspace, and the calendar's headings
fill = "selected"
border = "selected-border"
radius = 6

[background.task-active] # the focused window, and today
fill = "active"
border = "active-border"
radius = 6

[background.item]
fill = "highlight 0"
border = "highlight-border 0"
radius = 6
hover = { fill = "highlight 30", border = "highlight-border 30" }
pressed = { fill = "highlight 70", border = "highlight-border 70" }

[background.tooltip] # tooltips, menus, the calendar, panels and the on-screen display
fill = "surface"
border = "border"
radius = 10
```

What else there is to know:

- The corners of the bar and of popups are see-through. A click there may still count for them.
- What lies in a box is cut off at its curve, and the sign for a mistake moves in from the bar's
  corner. Icons keep their corners over a cell of their own size.
- With a large radius, more than about 8 pixels, menus, the calendar, panels and tooltips get as
  much padding as keeps their text clear of the corners. **The bar's items do not**: if a text is
  cut at a corner, give the item more `padding`.
- All four corners are alike. Level bars and separators stay square, and a theme file cannot set a
  radius, as it holds colours only.
- Where the calendar's `label_background` is round, its grid has lines between the cells only, and
  none around them.

## Icons

Icons are looked up by the Icon Theme specification in `panel.icon_theme`, its parents,
`hicolor` and the pixmap directories, under `~/.icons`, `$XDG_DATA_HOME`, `$XDG_DATA_DIRS` and
`~/.nix-profile/share`. Only PNG and SVG are read. A desktop entry may also name a file by its
absolute path.

A window gets the icon of the desktop entry that matches its application id (by file name,
`StartupWMClass`, the last part of a reverse-DNS name, or the program started). Failing that, a
theme icon named like the id, and failing that a generic one.

**Symbolic icons.** Some themes have an icon only as `NAME-symbolic`: a grey shape meant to take
the colour of the text around it. It is used when `NAME` is nowhere in the theme chain, and drawn
in `panel.symbolic_icon_color`, or in `menu.color` in a menu; its warning, error and success parts
keep colours of their own. The same goes for a name that ends in `-symbolic`. Pixels that an
application sends are shown as they are.
