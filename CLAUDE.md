# specbar

A Wayland status bar in Rust. Read `.specify/memory/constitution.md` (binding), `ROADMAP.md`
and `specs/*/` before changing anything.

`ROADMAP.md` is public and lists only what is open. A milestone that is finished is taken out in the
same change that finishes it (the changelog and its spec tell of it); a new one, or a change of plan,
is the maintainer's decision. Nothing about anybody's own setup goes in.

## Checks

All three must pass before a change is complete:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Plain `cargo test` must not need a compositor, a network or a real D-Bus bus. `tests/tray.rs`
starts a private `dbus-daemon` of its own, as `tests/battery.rs` does, and says so if there is none.
**Nothing in tests or the rig may use the real system bus or sound server**: the test harness and
the rig script point `DBUS_SYSTEM_BUS_ADDRESS`, `PULSE_SERVER` and `PIPEWIRE_REMOTE` at nothing.
Never change the desktop's volume or mute; `pactl` in a rig script only with `PULSE_SERVER`
naming a private server.

## User documentation

Standing rule, also after the roadmap is finished: **a change that users can see or configure
updates README.md, `docs/` and the screenshots in the same change.** The prose is for users:
plain, short, honest about what is untested.

- `docs/configuration.md` is the one reference for the configuration; the `contracts/` in
  `specs/` are history. `tests/docs.rs` fails for a key without a row, a wrong default, a TOML
  example that does not load and a broken relative link.
- `docs/troubleshooting.md` lists the messages on standard error: a new one goes there.
  `docs/from-tint2.md` maps tint2's settings.
- A change that users notice also gets a line under "Unreleased" in `CHANGELOG.md`.
  `scripts/release.py` makes the release from it (`docs/releasing.md`); only the maintainer runs it
  without `--dry-run`.
- What works, what is missing and what is untested is said in one place only: "Status" in
  README.md.
- Screenshots: `LABWC_BIN=<fork's labwc> scripts/screenshots.sh` rewrites `docs/images/` (see its
  header). Look at every image afterwards. Only the images with the clock in them should differ
  from before if nothing visible changed; do not commit those for the time alone.

## Headless rig

Never run specbar or test clients on the live Wayland session.

```sh
cargo build
scripts/headless-labwc.sh SCRIPT   # throwaway labwc and session bus; read the script's header
```

specbar is two processes: `$!` is the one that waits, the bar is its child
(`/proc/$!/task/$!/children`). A rig whose bar has no battery configuration runs the real
`notify-send` on a low battery: put a stub of it first in `PATH`, or D-Bus activation starts a
notification daemon on the rig's bus.

The rig's language is `C.UTF-8`; export `LANG=de_DE.UTF-8` in SCRIPT, or set `language`.

The rig's `XDG_CONFIG_HOME` is empty, so that no configuration of the desktop's user is read;
`RIG_CONFIG_HOME` names another. Never run the rig's labwc in a new PID namespace (`bwrap
--unshare-pid` around the whole rig): it takes the desktop's X server for gone and removes its
lock file in `/tmp`.

Inside SCRIPT: `wlr-randr`, `wlrctl`, `grim`; `$LABWC_PID` is the headless compositor.

- `cargo build --examples` gives `target/debug/examples/vpointer`, which can hold a button down
  (`move X Y down sleep 500 up`). Each run is a new pointer device, so pointer events need one run
  to have finished before the next.
- A left click on the empty desktop opens labwc's root menu, which then grabs the pointer. Start
  drags on the bar.
- Use `grim -o HEADLESS-1` at fractional scales. Set `GTK_USE_PORTAL=0 NO_AT_BRIDGE=1` for GTK
  test clients.
- Never let a click run a real program: configure a stub as `clock.command`.
- Never start the real launcher applications: configure `launcher.apps` with stub entries.
  `target/debug/examples/activate TITLE [FILE]` is a window that activates itself with its token
  once FILE exists.
- `target/debug/examples/toplevels APPID:TITLE ...` opens several windows and takes commands
  on standard input (open, child, title, close...; see its header). `wlrctl toplevel find
  app_id:X state:minimized` tells their state. `vpointer` also has the other buttons, wheel
  notches and touchpad swipes; after `wlr-randr` set `SPECBAR_LAYOUT=WxH` to the layout's size.
- `target/debug/examples/tray_item TITLE [KEY=VALUE...]` is a tray item (see its header), also a
  misbehaving one (`menu=huge`, `deep`, `hang`; `menu=demo` for pictures). Only ever on the rig's private bus: never run specbar or items against the
  desktop's bus, which has real applications on it.
- `target/debug/examples/vkeyboard esc | key CODE | down CODE | up CODE | mods MASK | type WORD |
  sleep MS` types by evdev code, in the layout of `VKEYBOARD_LAYOUT` and `VKEYBOARD_VARIANT`
  (`wlrctl keyboard type` cannot press Escape, and Xwayland misreads its letters).
- For a battery start a `dbus-daemon` of its own inside SCRIPT, export its address as
  `DBUS_SYSTEM_BUS_ADDRESS` and pipe commands into `target/debug/examples/fake_upower` (see
  `tests/common/upower.rs`). Give the bar stub commands, never the real `notify-send`.
- For the volume, pipe commands into `target/debug/examples/fake_pulse SOCKET` (see
  `tests/common/pulse.rs`) and give the bar `PULSE_SERVER=unix:SOCKET`; `volume.command` a stub,
  never `pavucontrol`. For a real server start one inside SCRIPT with null sinks only and no
  hardware modules: `pulseaudio -n -L module-null-sink -L "module-native-protocol-unix
  socket=PATH"` (see `specs/012-volume/quickstart.md`).
- With two outputs, `grim` of the whole layout finds a tooltip; `-o` only one of them.
- A binary run from a tmpfs counts its code as shared memory; compare total RSS.
- `SPECBAR_ZONE_FILE=PATH` stands in for `/etc/localtime`, to test zone changes.

### Other compositors

`scripts/other-compositors.sh sway|niri|wayfire|labwc SCRIPT` runs SCRIPT inside that
compositor, itself inside the headless labwc; `SWAY_BIN`, `NIRI_BIN` and `WAYFIRE_BIN` name
programs that are not in `PATH` (read the script's header). It keeps one virtual keyboard and
pointer alive and ends every process of the run. Hyprland needs a GPU render node even without
a screen and is not in the rig. A change to popups, the keyboard or the protocols the bar uses
is checked there too, and `docs/compositors.md` says what was found.

### tint2 for comparison

tint2 runs under Xwayland in the rig. Copy `~/.config/tint2/tint2rc` to a temporary directory,
change the copy (`panel_items` to the modules to compare), and in SCRIPT:

```sh
export HOME=$TMP/home; mkdir -p "$HOME"
xprop -root >/dev/null; sleep 2     # start Xwayland and its window manager first
tint2 -c "$TMP/tint2rc" &
sleep 40                            # without the usual services it takes 20-40 s to show
grim shot.png; kill $!
```

Run with `TIMEOUT=90`.

tint2 sees only X11 windows, and segfaults when one appears unless the root window has
`_NET_NUMBER_OF_DESKTOPS` and `_NET_CURRENT_DESKTOP` and each window `_NET_WM_DESKTOP`: set them
(`xprop -root -f _NET_NUMBER_OF_DESKTOPS 32c -set _NET_NUMBER_OF_DESKTOPS 1`, and python-xlib for
the windows). Its panel may then be missing from `grim`; read the window's own pixels with
python-xlib `get_image`.

### Keyboard layouts

A headless labwc has no keyboard, so no layouts to tell. Run a second one nested in it
(`WLR_BACKENDS=wayland`), with a `vkeyboard sleep 600000` held on the outer display: the inner
one gets the outer seat's keyboard (`scripts/screenshots.sh` does this). Layouts come from
`XKB_DEFAULT_LAYOUT` in the inner configuration's `environment`, and `kill -HUP` rereads them.
Keys that reach a nested labwc carry no XKB state change, so `grp:` options do not act there.

### Workspaces and the IPC

The IPC is that of the maintainer's labwc fork: build it from `../labwc` (read only, build
directory elsewhere) and run the rig with `LABWC_BIN` set to it. `/usr/bin/labwc` may be older,
which the bar shows as one flat list. Give `LABWC_CONFIG` an `rc.xml` with `<desktops><names>`
and keybinds (`GoToDesktop`, `SendToDesktop` with `follow` no, `ToggleOmnipresent`, `Iconify`),
and drive them with `wlrctl keyboard type KEY modifiers SUPER`; `labwc --reconfigure` is
`kill -HUP $LABWC_PID`. A PID mismatch: run the bar in `bwrap --unshare-pid --die-with-parent
--dev-bind / / --proc /proc`.

## Layout

- `src/main.rs`: arguments, configuration, exit status
- `src/lib.rs`: startup inside `zruntime::block_on`, signals
- `src/check.rs`: `--check` and its statuses; `--info` uses the same check
- `src/info.rs`: what `--info` prints, without a bar or the loop; a protocol or service that the
  bar starts to use gets a line there
- `src/supervise.rs`: the process the user starts, which runs the bar as a child and starts it
  again after a crash. No loop, no Wayland
- `src/watch.rs`: inotify on the files that are read again, through symlinks and missing
  directories; a further file (a theme) goes into `Source::new`'s list
- `src/wayland/app/reload.rs`: applying a new configuration to the running bar. Whatever is
  built from `Config` in `App::new` must be rebuilt in `App::apply`. `App::sections` has one
  `Config` per `[[monitor]]`, chosen by `bar_config(bar)`
- `src/event_loop.rs`: the Wayland socket on the loop, and the `App` trait it serves
- `src/mistakes.rs`: the window of the configuration's mistakes (which are kept and how they are
  laid out, no Wayland), from the parts that `--check` writes (`config/report.rs`).
  `src/wayland/app/mistakes.rs` is its popup, opened by the sign
- `src/config/`: the TOML file, its defaults and checks (`examples/config.toml` must equal the
  defaults); format in `docs/configuration.md`. `types.rs` is what the bar uses, `defaults.rs`
  every default (also those of `[button.NAME]` and `[script.NAME]`), `tables.rs` and `values.rs`
  the file as written (serde). `read/` reads and checks: `mod.rs` has the entry points and calls
  one method of `Reader` per table, in the order in which mistakes are reported; the other files
  there hold those methods, by kind. `form.rs` finds every mistake of form, `report.rs` collects
  and prints them, `suggest.rs` is "did you mean", `shape.rs` says which keys the types read.
  `read/warn.rs` has the warnings, `read/check.rs` the check
- `schema/specbar.schema.json`: for editors, made by `tests/schema.rs`
  (`SCHEMA_WRITE=1 cargo test --test schema` after a change of a key, a kind, a range or the
  guide's words)
- `src/sizes.rs`: the one rule for sizes that follow `panel.size`, and fitting a clock line to a
  narrow bar. A new length or font on the bar gets its default through `Sizes` in
  `Config::themed`, is commented out in `examples/config.toml` (a font there is given without a
  size) and is listed in the guide; popups keep their sizes. A bar is drawn with the `Config` of
  its section (`App::sections`), never with `self.config`'s sizes
- `src/style.rs`: colours, backgrounds, pointer states
- `src/corners.rs`: round corners: coverage, the one blend of border and fill, cutting contents
- `src/i18n.rs`: the bar's own words. A new text that a user sees is a `Key` there and an entry
  in every `translations/*.toml` (`en.toml` says where it appears; `tests/translations.rs`
  checks them), never a literal in a module; take `&Words`. An example script's words are in
  `examples/scripts/translations/` (every language, same checks), found beside the script as any
  script's are. `build.rs` lists the files
- `src/theme.rs`: the palette and the reader of theme files; nothing after `config/`
  knows of them. A new default colour is a role in `themes/default.toml` (and in Catppuccin's
  names in `themes/catppuccin-mocha.toml`), never a literal in `config/`
- `themes/`: the built-in themes, in the format of a user's theme file; `build.rs` embeds and
  lists them, so a new one is a file. `tests/data/theme-colours.txt` holds the colours of the
  first five: change it only with a colour that is meant to change
- `src/layout.rs`: panel items and their click targets (`ItemId`), along and across the bar;
  `Axis::turn` makes screen rectangles of them. A `[group.NAME]` is one box with its members,
  which are drawn with `Frame::Member`: no box of their own, a mark under the pointer
- `src/scene.rs`, `src/paint.rs`, `src/text.rs`: what a bar shows, and rasterizing it
- `src/pointer.rs`: hover, press and click
- `src/tooltip.rs`: which item's tooltip is up, and how one looks; text from outside is bounded
  and cleaned here. `src/wayland/app/tooltips.rs` gives each item its text and drives the popup
- `src/wayland/popup.rs`: popups of a bar and where they go, by its edge (tooltips and menus);
  `canvas.rs`: a surface with its buffers
- `src/wayland/app/panel.rs`: what the calendar, the volume's and a script's panel and the
  window of the mistakes share (opening, grabbing, closing). A new one goes into
  `close_panels` and `close_popups_on` too
- `src/clock.rs`, `src/timer.rs`: zone, ticks, real-time timer, zone file watch
- `src/calendar/`: dates, week numbers and which months a view has (`mod.rs`), and the scene,
  size and hit areas, also how several months fit beside the bar (`view.rs`); no Wayland.
  `src/wayland/app/calendar.rs` is the grab popup and the data source. The view of one month is
  never changed to fit
- `src/locale.rs`: names and first weekday of locales (`pure-rust-locales`, glibc's data)
- `src/clipboard.rs`: writing what was copied to each receiver, non-blocking and bounded
- `src/dbus.rs`: what the clients of D-Bus share: a call to the bus daemon, the connection, the
  delays between reconnects and the `Timing` of media and battery
- `src/tray/`: StatusNotifierItem over the session bus, no Wayland or drawing. `host.rs` is one
  future (watcher and host roles, items, actions, reconnect), `props.rs` reads and bounds what an
  item says, `watcher.rs` the interface served, `themed.rs` the item's own icon directory.
  `src/wayland/app/tray.rs` picks each icon and handles clicks
- The application menu: `src/appmenu.rs` reads the applications, sorts them into categories
  and searches them; `src/keymap.rs` turns key codes into text (libxkbcommon). No Wayland in
  either. `src/wayland/app/appmenu.rs` shows it in the popups of the tray menus, starts what is
  chosen and watches the directories; icons are loaded a few per turn of the loop. A rig for it
  needs a made-up `HOME` too, as `~/.nix-profile/share` is always searched, and an `rc.xml`
  without a root menu that could start real programs
- Tray menus: `src/tray/menu.rs` reads a dbusmenu layout into a bounded tree, `src/menu.rs` lays
  one level out (no Wayland), `src/wayland/app/menu.rs` opens the popups. Only the first popup
  grabs; destroy them deepest first, and before the bar's surface
- `src/wayland/app/keyboard.rs`: the keyboard, which the bar has only while a popup holds a
  grab; a popup that Escape closes gets an arm in `App::escape`. Surfaces keep interactivity
  `none`, except a bar with such a popup, which asks for `exclusive` (sway and niri hand over no
  keyboard otherwise). `App::update_keyboard` does both and sends the grab after a sync, so a new
  kind of grab popup is added to `App::grab_popups` and there
- `src/battery/`: UPower on the system bus, no Wayland or drawing. `upower.rs` is one future
  that reads everything again after a signal; `mod.rs` combines batteries, writes the tooltip and
  decides when commands run. `src/wayland/app/battery.rs` picks the glyph or the drawing
  (`src/symbols.rs`, in whole pixels) and runs them
- `src/volume/`: the sound server over PulseAudio's native protocol, no Wayland or drawing.
  `protocol.rs` frames and tagstructs, `client.rs` the socket on the loop (asking only for what
  `Want` names), `mod.rs` the devices, the arithmetic and the changes not yet confirmed,
  `view.rs` the panel's layout and hit areas. `src/wayland/app/volume.rs` draws the items of the
  volume and the microphone in use and clicks them; `volume_panel.rs` is the panel's popup
- `src/media/`: MPRIS players over the session bus, no Wayland or drawing. `bus.rs` is one future
  that reads a player again after its signal; `mod.rs` chooses the one shown.
  `src/wayland/app/media.rs` draws it; its caption is drawn as a script's. Players in tests and
  rig are made up (`tests/common/mpris.rs`), only on a private bus
- `src/brightness/`: the backlight: sysfs with inotify, set through logind. No Wayland.
  `src/wayland/app/power.rs` draws it, and keeps an idle inhibitor on every bar for keep-awake.
  `SPECBAR_BACKLIGHT_DIR` stands in for `/sys/class/backlight`: tests and rig set it, and never
  touch the real one or the real logind
- `src/osd.rs`: the on-screen display without Wayland: which changes it shows (not the first
  report, another device or what the bar itself asked for) and its scene.
  `src/wayland/app/osd.rs` watches the sound and the backlight, is told of mains power by the
  battery and of a layout switch by the IPC client (`take_switched`), and owns the layer surface
  and the timer, which exist only while it is shown. What it watches is started for it alone
  (`volume::want`, `power::wanted`, `battery::wanted`, `ipc_use`); the battery's commands run only
  with its item
- `src/xkb.rs`: short names of keyboard layouts from the descriptive names labwc tells, by the
  XKB rules files. `src/wayland/app/layouts.rs` holds the layouts the IPC reports and handles
  click and wheel
- `src/script/`: the commands of `[script.NAME]`: `output.rs` reads what they print, `mod.rs`
  runs them on the loop, each in a process group under a guard shell. No Wayland.
  `src/wayland/app/scripts.rs` decides which run and what their items show.
  `translations.rs` finds and reads a script's words; `src/wayland/app/script_words.rs` watches
  them
- A script's `panel`: `src/script/panel.rs` bounds it, `view.rs` lays it out (no Wayland),
  `src/wayland/app/script_panel.rs` is its popup. The bar knows nothing of what is in it
- `src/spawn.rs`: detached commands, reaped on SIGCHLD
- `src/windows.rs`: the windows and the tasks to show for them; no Wayland types, nothing about
  drawing. `src/wayland/toplevels.rs` feeds it and sends the requests
- `src/workspaces.rs`: the workspaces; `src/wayland/workspaces.rs` feeds it and switches
- `src/indicator.rs`: the workspace indicator's cells, grid and the switches not yet answered;
  no Wayland or drawing. `layout.rs` draws it
- `src/ipc/`: the labwc IPC (`LABWC_IPC_SOCK`): `protocol.rs` frames and tree, `client.rs` the
  socket on the loop, with timeout and backoff. `Wants` says whether the window list, the
  keyboard layouts or both are used, over one connection; `input` is subscribed by its own request,
  as a labwc without it answers with failure
- `src/placement.rs`: which window is in which workspace's box. Read
  `specs/005-workspace-taskbars/research.md` (races) before changing it
- `src/apps.rs`: which icon the windows of an application id get, from `.desktop` files
- `src/desktop.rs`, `src/launcher.rs`: desktop entries, and the commands that start them
- `src/icons/`: theme lookup, bounded PNG/SVG decoding and the cache. All modules get icons from
  `Icons::get(name_or_path, device_pixels, adjust, color)`, drawn with `Op::Icon`; the colour is
  for symbolic icons. An SVG that something names by its path (tray items, desktop entries) is
  drawn by `helper.rs` in a process of its own, bounded in time and memory; `main` calls its
  `serve` first
- `src/asb.rs`: tint2's alpha/saturation/brightness (`*_asb`)
- `src/file.rs`: bounded reading of files
- `src/wayland/`: globals and events (`app.rs`), one layer surface per output (`bar.rs`), buffers,
  starting with an activation token (`activation.rs`)
- `debian/`: the package; `licences.py` collects the linked crates' licences at build time
- `tests/common/mod.rs`: fake compositor for running the binary
- `tests/`: exit statuses, configuration errors, idleness, surfaces, launching, D-Bus on the loop,
  tooltips (the popup protocol), Escape on a menu (`escape.rs`), a bar on each edge (`edges.rs`:
anchors and popup positions), the taskbar (windows, pointer and wheel played by the fake
  compositor; its session is in
  `tests/common/session.rs`), the IPC client against a fake socket, both together,
  the tray host against a private bus (`tray.rs`, with the items of `common/item.rs`), the
  battery against a private bus with a made-up UPower (`battery.rs`, `common/upower.rs`), the
  backlight against a made-up logind (`brightness.rs`), keep-awake (`keep_awake.rs`), the
  keyboard layout item against a made-up IPC (`keyboard_layout.rs`), the
  script runner and `script:` items (`scripts.rs`, `script_items.rs`), their
panel (`script_panel.rs`), the
  volume against a made-up sound server (`volume.rs`, `volume_panel.rs`, `common/pulse.rs`), the weather example
  script against a made-up `curl` (`weather.rs`, needs `jq`; never the real service), and the
  media players against a private bus with made-up ones (`media.rs`, `common/mpris.rs`), the
  other example scripts against made-up programs (`example_scripts.rs`), buttons
  (`buttons.rs`), the on-screen display (`osd.rs`), the application menu (`appmenu.rs`), the workspaces and their indicator
  (`workspaces.rs`, `indicator.rs`), the
  user documentation (`docs.rs`), reloading (`reload.rs`), per-monitor sections
  (`monitors.rs`), the window of the mistakes (`mistakes_window.rs`), the restart after a crash (`restart.rs`), the calendar (`calendar.rs`, which reads what it shows by
  pasting a clicked day)

## Adding a module

Add an `Item` to `config/types.rs` (and its name to `ITEMS`) with its table (its type there, its
defaults in `defaults.rs`, its keys in `tables.rs`, its reading in `read/`), give it a length and
a draw arm in `layout.rs` (registering a `Target` per clickable part), and handle its clicks in `App::click`. Set
`App::dirty` when its state changes; bars are redrawn only if their scene differs.
A mistake of a key is reported with `Reader::mistake` or `mistake_with` at the span of the value
(or the key) and the method goes on with the default; never return early, and report nothing that
only follows from another mistake. A warning is added in `read/warn.rs`: only for what differs from
the default, and none for the examples or the guides (`tests/check.rs`). New messages get an
example in `tests/data/mistakes/` (`CHECK_WRITE=1` writes the expected output) if they look new, a
row in `docs/troubleshooting.md`, and the schema is written again.

A new item with a box of its own takes and draws it through `Frame` (`own`, `push`), so that it
has none in a group. What asks which items a bar shows uses `Config::leaves`, `placed` or `shows`,
never `panel.items`, which has groups in it.

A target is named by `ItemId`: the module (the item's place in `Config::placed`), its box (`group`,
a workspace's identity or 0) and a `Part`. Name things that can
move, such as windows, by identity and never by position.

A tooltip for the items of a module is an arm in `App::tip_text`
(`src/wayland/app/tooltips.rs`); placing, drawing and updating it follow. The text may change at
any time and may be anything.

## Rules of drawing

- Lay out in logical pixels; `paint.rs` scales. Borders and glyphs land on whole physical pixels.
- A bar is on any edge. Geometry in `layout.rs` is that of a vertical bar and is turned as it
  is emitted; only text is measured and placed per direction (`Advances`, horizontal bars only).
  The edge and thickness are fields of each `Bar`: take them from it, not from the configuration.
  A change must leave the left bar's pixels alone.
- Text as Pango lays it out: ascent and descent rounded up separately, whole-pixel advances.
- No frame callbacks, and no timer while nothing shown can change.
- Round corners are `radius` of a background, drawn and kept in `src/corners.rs`: what lies
  within a rounded box's rectangle is its content and is cut at its curve, what is on exactly that
  rectangle is not. So push a box before what is in it, and give it `radius: background.radius`.
  Popups take their padding from `Background::popup_padding`. With radius 0 the painting must
  stay as it is.

A button of the user's own is not a module: `[button.NAME]` is drawn as a launcher cell
(`layout::Face`), in the launcher or in `Item::Buttons`; `src/wayland/app/buttons.rs` runs it.

## Rules of the loop

- One thread. `zruntime` is the only loop; there is no calloop, tokio or async-io.
- Create zbus connections and zruntime registrations inside the `block_on` in `lib.rs`, using
  `SharedRuntime::current()`. Elsewhere zruntime starts a helper thread.
- Never block the thread: no roundtrips or blocking I/O.
- `zruntime::sleep` is monotonic; a wall clock needs a `CLOCK_REALTIME` timerfd.
- No smithay-client-toolkit: it binds globals only through a blocking roundtrip.
