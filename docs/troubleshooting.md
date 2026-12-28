# Troubleshooting

specbar prints what goes wrong to standard error, each line starting with `specbar:`. When labwc
starts it from `autostart`, that output goes where labwc's goes. To read it, stop the running bar
(`pkill -x specbar`) and start `specbar` from a terminal.

## What to look at first

`specbar --info` starts no bar and disturbs none that runs. It prints the version, which
configuration file is used and whether it is good, the language, where the
[translations](configuration.md#a-script-and-the-bars-language) of each script are looked for, and
what the compositor and the session offer, with what you lose for each thing missing:

```
specbar 0.1.0
configuration: ~/.config/specbar/config.toml, good
language: de
compositor: wayland-0, connected, 1 outputs
  zwlr_layer_shell_v1: version 4
  ext_workspace_manager_v1: missing: no workspaces
labwc IPC (window list, keyboard layouts): LABWC_IPC_SOCK not set
```

Run it in a terminal of the same session, with the same `-c FILE` if you use one, and add its output
to a [report of a problem](https://github.com/RainerKuemmerle/specbar/issues/new/choose). Your home directory is shown as `~`; names of your scripts are in it.
Its status is 1 if the configuration is bad. To check only the file, run
[`specbar --check`](configuration.md#checking-the-configuration).

## It does not start

The exit status is 1, or 2 for wrong arguments.

Mistakes of the configuration and of theme files are told
[all at once](configuration.md#checking-the-configuration), each like this:

```
FILE:LINE:COLUMN: error: KEY: what is wrong
  LINE | the line of the file
       |        ^^^^^
   = did you mean "name"?
```

A syntax error, such as a missing quote or bracket, is told alone: nothing after it can be read.
In the table is what follows `error: `.

| Message | What to do |
|---|---|
| `unexpected argument: X`, `-c needs a path` | `specbar --help` lists the options |
| `KEY: unknown key "X"` | No such key in that table. The message says which key is meant, which table has it, or lists the keys. See the [configuration guide](configuration.md) |
| `KEY: expected a whole number, not a string` and the like | The value is of the wrong kind |
| `KEY: N is not within LOW to HIGH`, `KEY: unknown value "X"`, `KEY: invalid …` | A number out of range, or a word, colour, font, time format or action that there is not |
| `KEY: no background "NAME"` | Define `[background.NAME]`, use a built-in name, or `"none"` |
| `panel.items: no [button.NAME]`, `launcher.apps: no [button.NAME]` | A `"button:…"` names a button that has no table |
| `button.NAME: expected either icon or glyph`, `expected a command or a menu` | A button needs one picture, and a `command` or `menu = "apps"` |
| `button.NAME: command and menu exclude each other` | Remove one of the two |
| `button.NAME: font and color are for a glyph, not an icon` | Remove them, or use `glyph` |
| `button.NAME: a name is letters, digits, "-" and "_"` | Rename the button |
| `panel.items: unknown item "X", …` | The message lists the items there are |
| `panel.items: no [group.NAME]` | A `"group:…"` names a [group](configuration.md#groupname) that has no table |
| `group.NAME.items: expected at least one item` | A group needs `items` |
| `group.NAME.items: the taskbar cannot be in a group, …`, `a group cannot be in a group` | Put them in `panel.items` themselves |
| `group.NAME: a name is letters, digits, "-" and "_"` | Rename the group |
| Warning `group.NAME: is not used: no items names it` | Put `"group:NAME"` in `panel.items`, or remove the table |
| Warning `…: "X" is on the bar twice` | An item is listed again, in a [group](configuration.md#groupname) or beside one. It is shown twice; remove one |
| `theme: unknown theme "X": …` | Use a built-in name, or put `themes/X.toml` beside the configuration file |
| `KEY: unknown colour "X"` | No theme or `[palette]` entry has that name. `accent = "mauve"` needs a Catppuccin theme |
| `palette.X: the names refer to each other in a circle` | A name, through others, stands for itself |
| `palette.X: a name is a-z, digits, "-" and "_"` | Rename it |
| `palette: more than 256 names` | Remove some |
| `panel.items: no [script.NAME]` | A `"script:…"` names a script that has no table |
| `script.NAME: expected exec` | A script needs a command |
| `script.NAME: timeout is for a script with an interval` | Remove `timeout`, or set `interval` |
| `script.NAME: expected an icon or glyphs, not both` | Remove one |
| `script.NAME: a name is letters, digits, "-" and "_"` | Rename the script |
| `launcher.terminal: expected a program` | The list must not be empty |
| `language: expected a code such as "de" or "pt_BR", not "X"` | Give a two or three letter code, or `""` for the session's [language](configuration.md#language) |
| `clock.lines: expected 1 to 4 lines` | Give one to four lines |
| `KEY: unknown time zone "NAME"` | Use a name of the tz database, such as `Europe/Berlin` (`timedatectl list-timezones` lists them), or `"local"`. If every name is unknown, install the database (`tzdata`) |
| `KEY: unknown locale "NAME"` | Name it as glibc does, such as `de_DE` or `en_GB` |
| `calendar.clocks: expected at most 8 clocks` | Remove some |
| `No such file or directory` | The file given with `-c` does not exist |
| `not a regular file`, `larger than 1048576 bytes`, `not UTF-8`, `Permission denied` | The configuration file cannot be read |
| `cannot connect to the Wayland compositor: …` | Start it inside a Wayland session (`WAYLAND_DISPLAY` set) |
| `the compositor does not offer NAME` | specbar needs `wl_compositor`, `wl_shm` and `zwlr_layer_shell_v1`. Compositors without layer shell, such as GNOME's, cannot run it |
| `lost the Wayland connection: …` | The compositor ended, or reported a protocol error. In the second case please report the line |
| `cannot set up the event loop: …` | A system error; the reason follows |

## It vanishes, or comes back by itself

Two processes are called `specbar`: the one you started, and the bar, its child. After a crash of
the bar it is started again, and the crash is in the log. Please report it.

| Message | Meaning |
|---|---|
| `crashed (REASON); starting it again` | A panic (`exit status: 101`, with the panic's own message above) or a fatal signal |
| `crashed (REASON), too often; giving up` | The fourth crash within a minute. specbar ends with status 101, or 128 plus the signal |
| `cannot restart after a crash: …` | A system error; the bar runs without this safety net |
| `cannot ask to end with the supervisor: …` | A system error: if the first process is killed, stop the second yourself |

A kill with SIGKILL, such as the kernel's for lack of memory, counts as a crash. To stop specbar,
send SIGTERM or SIGINT to either process, or run `pkill -x specbar`. A battery warning may come
once more after a restart. Tray icons come back for applications that register again when a new
tray appears, as most do.

## A change of the configuration does not show

A small warning sign at the start of the bar says that the saved file has a mistake. Rest the
pointer on it for the first one, click it for
[all of them](configuration.md#the-window-of-the-mistakes), or run `specbar --check`.

| Message | What to do |
|---|---|
| `FILE:LINE:COLUMN: error: …` as [above](#it-does-not-start) | The saved file has a mistake: the bar keeps what it had. Correct it and save |
| `cannot watch DIR: …` | That directory cannot be watched, for instance because it is not readable or `fs.inotify.max_user_watches` is used up. Restart specbar to apply changes made there |
| `cannot watch the configuration: …; changes need a restart` | inotify failed, often `fs.inotify.max_user_instances` is used up |

Nothing is said if the file says the same as before. A `[[monitor]]` section that matches no
monitor is not an error: compare its `name` and `description` with what `wlr-randr` shows.

## No workspace boxes, only one list

The boxes need three things:

1. A labwc with the IPC of the fork named in the [README](../README.md#requirements). Upstream
   labwc and other compositors do not have it.
2. `LABWC_IPC_SOCK` in specbar's environment. Check with `echo $LABWC_IPC_SOCK` in a terminal of
   the session. labwc sets it for what it starts; after installing the fork, log out and in.
   **Without the variable specbar says nothing** and shows one list.
3. The `ext-workspace-v1` protocol, which current labwc offers.

| Message | Meaning |
|---|---|
| `labwc IPC: REASON; showing one list of windows` | The connection failed or broke. specbar tries again, waiting longer each time, up to 30 seconds, and brings the boxes back when it succeeds |
| `labwc IPC: it knows none of the windows; showing one list of them` | The IPC answered but its windows are not the ones specbar sees: an older IPC, a socket of another labwc, or specbar running in a sandbox with its own process ids |

Reasons you may see: `Connection refused` or `No such file or directory` (a stale
`LABWC_IPC_SOCK`), `closed` (labwc ended the connection), `no reply` (no answer within 5 seconds),
`not a labwc IPC message`, `a message of N bytes`, `malformed message: …` and
`the subscription was refused` (the other end is not the IPC this version expects).

If you prefer one list, start the bar with `LABWC_IPC_SOCK= specbar`.

## Keyboard layout

The `keyboard-layout` item is hidden with one layout, without a physical keyboard, and unless
labwc's IPC has keyboard layouts ([configuration](configuration.md#keyboard_layout)). Check
`echo $LABWC_IPC_SOCK` as above. The same messages come from the [on-screen
display](configuration.md#osd) with `"keyboard-layout"` in `show`, without the item.

| Message | Meaning |
|---|---|
| `labwc IPC: no keyboard layouts from this labwc` | The IPC is there, but of a labwc without them. The workspace boxes are not affected |
| `labwc IPC: the layout was not switched` | labwc refused the command |
| `labwc IPC: REASON; not showing the keyboard layout` | The connection failed or broke, and nothing else uses it. It is tried again, as below |

With a taskbar or the workspace marks, a lost connection is reported by their message.

## Workspace marks

Without a taskbar, the IPC is only used for the marks of the [workspace
indicator](configuration.md#workspaces) (`mark_occupied`), and the two messages end in
`; not marking workspaces`.

## No workspace indicator, or no marks

The indicator needs `"workspaces"` in `panel.items` and a compositor with `ext-workspace-v1`;
without it the module takes no room and specbar prints nothing. The marks also need
`mark_occupied = true` and the IPC, as the boxes above do.

## The taskbar is empty

The compositor does not offer `zwlr_foreign_toplevel_manager_v1`. specbar prints nothing then.

## The tray

| Message | Meaning |
|---|---|
| `no session bus; running without a tray` | Neither `DBUS_SESSION_BUS_ADDRESS` nor `$XDG_RUNTIME_DIR/bus` is there. Start the session with a D-Bus session bus |
| `session bus: REASON; running without a tray` | The connection failed or broke. specbar tries again, waiting longer each time, up to 30 seconds |
| `tray: too many items; some are not shown` | More than 64 items, or 16 of one application |

An application's icon is missing:

- It may only know the X11 tray. `nm-applet` needs `--indicator`: in `~/.config/labwc/autostart`
  write `nm-applet --indicator &`.
- It may have looked for a tray before specbar ran. Most applications notice a new tray; restart
  one that does not.
- It may say it is passive (nothing to show), which hides it, as in most trays.
- With another tray running, such as waybar's, both show the same items.

Right click shows no menu:

- An application that does not answer within two seconds gets none; click again.
- An item without a menu of its own kind is asked to show one itself, which many cannot do on
  Wayland.

## The media item

It is hidden while no player runs that offers MPRIS; some players need that turned on in their
settings. `busctl --user list | grep mpris` shows who is there.

| Message | Cause |
|---|---|
| `no session bus; running without media` | Neither `DBUS_SESSION_BUS_ADDRESS` nor `$XDG_RUNTIME_DIR/bus` is there |
| `session bus: REASON; running without media` | The connection failed or broke. specbar tries again, waiting longer each time, up to 30 seconds |
| `media: too many players; some are not shown` | More than 16 player names are on the bus |

## The battery

Nothing is shown on a machine without a laptop battery. `upower -d` lists what UPower knows: a
battery counts if it is of type battery, has `power supply: yes` and is present. The [on-screen
display](configuration.md#mains-power) with `"power"` asks UPower too, without the item, and the
messages below are the same.

| Message | Meaning |
|---|---|
| `system bus: REASON; running without a battery` | The connection to the system bus failed or broke. specbar tries again, waiting longer each time, up to 30 seconds |
| `UPower is not running; no battery until it is` | UPower is not installed or cannot be started. The battery appears when UPower does |

The icon is a box or missing: you set a `font` or glyphs that are not installed; see
[`[battery]`](configuration.md#battery). No notification: the
commands need `notify-send` and a notification daemon.

## The volume

Nothing is shown if `"volume"` is not in `panel.items`, if there is no sound server, or if the
server has no default output. `pactl info` shows what the server answers.
`"microphone-in-use"` shows nothing while nothing records; `pactl list source-outputs` shows what
does.

The click does not open the panel: `volume.command` is set in your configuration, and runs
instead. Remove the line, or set it to `""`.

| Message | Meaning |
|---|---|
| `sound server: REASON; no volume until it is back` | The connection failed or broke. specbar tries again, waiting longer each time, up to 30 seconds |

Reasons you may see: `No such file or directory` or `Connection refused` (no server at that
socket), `closed`, `no reply` (no answer within 5 seconds), `the server refused the connection`
(authentication), `protocol version N is too old` and `invalid message: …`.

Nothing at all is said or shown if `PULSE_SERVER` names only servers over TCP.

## Brightness

Nothing is shown if `"brightness"` is not in `panel.items` or if `/sys/class/backlight` is empty
(desktop computers, external monitors).

| Message | Meaning |
|---|---|
| `cannot set the brightness: REASON` | logind refused or did not answer. It sets the backlight only for the user of the active session |
| `cannot watch FILE: REASON` | Changes made elsewhere will not show |

## The screen locks although keep-awake is on

Keep-awake reaches what waits for the compositor's idle notification (`swayidle`'s `timeout`).
Locks on suspend or lid close do not. See [keep-awake](configuration.md#keep_awake).

## A script shows nothing, `!` or stays dimmed

Rest the pointer on it: the tooltip says how the last run failed (`ended with status 127` means
that a command in it was not found; labwc's `PATH` may be shorter than your terminal's). A script
that prints nothing and has no `icon` or `glyph` takes no room: run its command in a terminal.
What it writes to standard error is in the bar's log. A script that keeps running must not
buffer its output; many programs have an option for that, such as `grep --line-buffered`.

The disk, update and notification scripts say what is wrong in their tooltip. The notification
item is hidden while no notification daemon runs, and with one that is not dunst.

## A script speaks English

Its words come from a folder `translations` [beside the script](configuration.md#a-script-and-the-bars-language),
or from the one that `translations` in its table names. A folder that is not beside the script, or
a command in which the script cannot be seen, is not reported: check the rule there, or set
`translations`. A language without a file is not reported either.

| Message | Meaning |
|---|---|
| `translations: DIR: No such file or directory`, `… DIR: not a directory` | What `translations = "DIR"` names is not there |
| `translations: FILE: not TOML: line N: …`, `… no [text] table`, `… not UTF-8` | Nothing of the file can be used |
| `translations: FILE: larger than 65536 bytes`, `… not a regular file`, `… Permission denied` | The file cannot be read |
| `translations: FILE: NAME: …`, `… [language] plural: missing or unknown`, `… more than 256 texts` | That part is left out and the rest is used; `(and N more)` counts further mistakes. The file format is in [translating](translating.md#translations-for-scripts) |
| `cannot watch the scripts' translations: …; changes need a restart` | inotify failed, often `fs.inotify.max_user_instances` is used up |

Each is said once, and again only after it was mended in between.

## The weather shows `?` or `–`

The tooltip of [the weather script](configuration.md#the-weather) says why.

| Tooltip | What to do |
|---|---|
| `weather.sh: give latitude and longitude, …` | Put two numbers with a decimal point after the script's name in `exec` |
| `weather.sh: curl is not installed` (or `jq`) | Install it |
| `weather.sh: TEMPERATURE is C or F` (or `WIND`, `SYMBOLS`) | Correct the setting |
| `weather.sh: cannot write to its cache directory, …` | Make `~/.cache/specbar` writable; without it the script could not keep to its 15 minutes |
| `No weather: the weather service cannot be reached.` | No network. It tries again after 2 minutes |
| `No weather: the request failed.` | A time-out, a server error, too many requests from your address or an answer that could not be read. It tries again after 15 minutes |
| `No weather: the weather service refused the request.` | The service did not accept it. It tries again after 15 minutes; if it stays, the script may be out of date |
| `No weather: nothing has been fetched yet.` | Wait for the next run |

A click that opens no panel: the script's table has a `command`, which wins (remove it), the
item shows `?` or `–` and so has nothing to show, or the copy of `weather.sh` is an earlier one.

A dimmed temperature is old; the tooltip says how old, and so does the first line of the panel. A box in place of the symbol means that
no installed font has it: install a Nerd Font or set `SYMBOLS=unicode`. To ask again at once,
remove the files `weather-*` in `~/.cache/specbar`.

## Icons are missing or generic

| Message | What to do |
|---|---|
| `icon "NAME": no such icon` | The theme has no icon of this name. Set `panel.icon_theme` to an installed theme, or install the icon |
| `icon "NAME": FILE: REASON` | The file is broken or not supported (only PNG and SVG; no `.svgz`; SVG text and embedded images are not drawn) |
| `icon "NAME": FILE: takes too long to draw`, `… cannot be drawn` | An SVG that a program or desktop entry names by its path gets one second and 512 MB. A normal icon needs some milliseconds: replace the file |
| `icon "NAME": FILE: not drawn, as others took too long` | Several such files came one after the other. The bar draws no more of them for a while, so that it goes on working |
| `FILE.desktop: REASON` | A launcher entry was left out. Check the path in `launcher.apps` and the entry |

There is no launcher until `launcher.apps` names desktop files; the default list is empty. A
launcher that is missing entries usually has a wrong path there. A window with a generic icon has an application id that no
desktop entry matches; adding `StartupWMClass=ID` to its entry helps. Desktop entries in
`launcher.apps` are read again only when the configuration changes, so save it or restart
specbar after changing them.

## The application menu

| Message | Meaning |
|---|---|
| `cannot read the keymap: typing does not work` | The keyboard's layout could not be read (larger than 1 MiB, or broken). The pointer still works, and Escape |
| `cannot watch the applications: REASON; changes need a restart` | inotify failed, often `fs.inotify.max_user_watches` or `max_user_instances` is used up |
| `cannot watch DIR: REASON` | Changes in that directory will not show until a restart |
| `cannot run PROGRAM: REASON` | An entry, or a command of `[app_menu]`, could not be started |

An application is missing: its `.desktop` file has `NoDisplay` or `Hidden`, is meant for another
desktop (`OnlyShowIn`, `NotShowIn`), names a `TryExec` that is not installed, is broken, or is
not below an `applications` directory of `XDG_DATA_HOME` or `XDG_DATA_DIRS` as specbar sees
them. An entry of the same name in an earlier directory hides it. labwc's `autostart` may have
other variables than your terminal.

Typing does nothing: the compositor gives the keyboard to the menu only when it was opened by a
click, and specbar has no input methods.

## Fonts look wrong

| Message | What to do |
|---|---|
| `no font is installed, so nothing written is shown: …` | Install a font, such as the package `fonts-dejavu-core`, and start specbar again. Until then icons and drawn symbols are all that is shown |
| `no font of family "NAME", using a monospace font` | Install the font, or name an installed one in the key that names it. `fc-list : family` lists the families |

The defaults ask for `monospace` and `sans-serif`, which resolve to installed fonts.
[examples/tint2.toml](../examples/tint2.toml) asks for *UbuntuMono Nerd Font Mono* and
*Liberation Sans*: without them, change its `font` keys. Fonts are read from the system's
directories and from `~/.local/share/fonts` and `~/.nix-profile/share/fonts`.

A battery or speaker drawn as a plain shape instead of an icon font's glyph is not a fault: no
installed font has the glyph, or the configuration asks for the drawing (`battery.icons = []`). A button's `glyph` has no such substitute; install a
[Nerd Font](https://www.nerdfonts.com/) or use `icon`.

## Clicks do nothing

| Message | What to do |
|---|---|
| `cannot run "COMMAND": …` | The program of a launcher entry, `clock.command`, `volume.command`, a button or a command of `[battery]` could not be started |

`clock.command`, if not `"calendar"`, is run by `sh -c`, so a program that is not installed fails
inside the shell, without a `specbar:` line.

The calendar needs a compositor with `xdg_wm_base` popups, as tooltips do. A click on a day does
nothing if the compositor has no clipboard (`wl_data_device_manager`). If a pasted date is gone
after specbar was restarted, that is how Wayland's clipboard works; a clipboard manager such as
`cliphist` keeps it.

## The clock

| Message | Meaning |
|---|---|
| `cannot read the time zone, using UTC: …` | Check `TZ` and `/etc/localtime` |
| `cannot watch the time zone: …` | A later change of the zone needs a restart |
| `cannot set the clock timer: …`, `the clock timer failed: …` | A system error; the clock may stop. Please report it |

## Drawing

| Message | Meaning |
|---|---|
| `cannot create a buffer: …` | No shared memory for a surface; usually the system is out of memory |
