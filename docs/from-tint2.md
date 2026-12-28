# Coming from tint2

specbar is a Wayland bar that looks and works much like a tint2 panel. It does **not** read
`tint2rc`: you write a [specbar configuration](configuration.md) from it, which for most panels
takes a few lines. [Switching from another bar](switching.md) says how to install specbar, try
it beside your bar, start it with labwc and go back.

## From X11 to Wayland

tint2 is an X11 program. Under labwc it can only run through Xwayland, where it sees X11 windows
and X11 tray icons alone. For a bar on Wayland this changes:

- **Tray icons** must use the StatusNotifierItem protocol. Icons of the old X11 tray do not
  appear. Most current applications use the new one; some have an option for it, such as
  `nm-applet --indicator`.
- **The window manager's menu** (`wm_menu`) cannot be opened from a bar. labwc opens its menu on
  the desktop.
- **X11 tools in button actions**, such as `xdotool` or `wmctrl`, only reach X11 windows, not
  Wayland ones. Use labwc keybindings, or tools made for Wayland such as `wlrctl`; for
  screenshots, `grim`.
- **Virtual desktops** are labwc's workspaces (`<desktops>` in its `rc.xml`).

## Step by step

### 1. Find your tint2rc

It is usually `~/.config/tint2/tint2rc`. If tint2 is started with `-c FILE`, it is that file
(look where tint2 is started, or in `ps -o args= -C tint2`). Without one of your own, tint2 used
`/etc/xdg/tint2/tint2rc`.

Start with an empty `~/.config/specbar/config.toml` and add to it step by step. Keep specbar
running while you do: it follows every save, and names a mistake on standard error.

### 2. Items, edge and size

`panel_items` is a string of letters; `panel.items` is a list in the same order. `L` is
`"launcher"`, `T` `"taskbar"`, `S` `"tray"`, `B` `"battery"`, `C` `"clock"` and `P`
`"button:NAME"`. Leave out `:`, `F` and `E`: specbar has no separators, free space or executors.

The last word of `panel_position` (`horizontal` or `vertical`) and one of the first two give
`panel.position`: `top` or `bottom` for a horizontal panel, `left` or `right` for a vertical one.
The thickness, `panel.size`, is the second number of `panel_size` for a horizontal panel and the
**first** for a vertical one. specbar's bar always covers the whole edge. Icons, text and
spacing that you do not set [follow `size`](configuration.md#sizes-that-follow-the-bar); what
you translate from your `tint2rc` stays as you write it.

### 3. Colours (backgrounds)

tint2 numbers its backgrounds in the order in which they are defined in the file, starting at 1;
each definition usually begins with `rounded =`. `0` means none. The numbers mean something only
in your own file, so translate by use:

1. Find the line that uses a background, such as `clock_background_id = 2`.
2. Take the colours of the second definition.
3. Write them as a `[background.NAME]` table, with a name of your choice, and give that name to
   the matching specbar key, here `clock.background`. The tables [below](#settings) list the
   keys. `0` is `"none"`.

Colours are written the same way: tint2's `#000000 60` is `"#000000 60"`. A background you do not
translate keeps specbar's dark default. `rounded = 6` is `radius = 6`. Gradients have no counterpart.

tint2 puts a background behind each of its items and none around several. In specbar a
[`[group.NAME]`](configuration.md#groupname) can: for a tray, battery and clock in one box, write
`panel.items = ["launcher", "taskbar", "group:status"]` and `[group.status]` with
`items = ["tray", "battery", "clock"]`.

### 4. Launcher

Each `launcher_item_app` is one entry of `launcher.apps`. specbar wants the full path of each
desktop file; find it with

```sh
find /usr/share/applications /usr/local/share/applications ~/.local/share/applications -name 'NAME.desktop'
```

`launcher_apps_dir` has no counterpart: list the files. Set `panel.icon_theme` to the theme you
used (`launcher_icon_theme`, or your desktop's theme if tint2 took it from there).

### 5. Clock

`time1_format` and `time2_format` are the lines of the clock: `clock.lines` in a vertical bar,
`clock.horizontal_lines` in a horizontal one. The formats are written the same way. A font is a
family and a size, such as `"sans-serif 9"`: write `sans-serif` for tint2's `sans`, and drop
words such as `bold`, which specbar does not take. Without the size (`"sans-serif"`) the font
follows the bar. A click opens specbar's calendar: one month
on the left button, three on the middle one, a year on the right one. If you ran programs with
`clock_lclick_command`, `clock_mclick_command` or `clock_rclick_command`, put them in
`clock.command`, `clock.middle_command` and `clock.right_command`; `""` is a button that does
nothing.

### 6. Battery, tray, tasks, tooltips and buttons

Go through the remaining lines of your file with the tables [below](#settings). What the file
sets to tint2's usual value can be left out.

Three things to check:

- tint2 shows task titles if `task_text = 1`. specbar shows **icons only**.
- The scroll actions `prev_task` and `next_task` of tint2's sample files do not exist. Leave
  the two lines out to keep specbar's (show and minimize), or set them to `"none"`.
- specbar's battery runs `notify-send` when it is low and when mains power changes. If you set
  `battery_low_cmd`, take yours; `""` runs nothing.

### 7. Compare

Run `specbar` beside your old bar ([how](switching.md#2-try-it-beside-the-running-bar)) and
change what differs.

## A worked example

Part of a `tint2rc`, for a horizontal panel at the bottom:

```ini
# the first background
rounded = 0
border_width = 0
background_color = #222222 90
border_color = #000000 0
# the second background
rounded = 0
border_width = 1
background_color = #3465a4 60
border_color = #729fcf 100

panel_items = LTSC
panel_size = 100% 32
panel_position = bottom center horizontal
panel_background_id = 1

launcher_icon_theme = Adwaita
launcher_item_app = /usr/share/applications/firefox.desktop

task_active_background_id = 2
mouse_right = close
mouse_scroll_up = prev_task
mouse_scroll_down = next_task

time1_format = %H:%M
time1_font = sans bold 9
time2_format = %A %d %B
time2_font = sans 7
```

The specbar configuration for it:

```toml
[panel]
position = "bottom"
size = 32
items = ["launcher", "taskbar", "tray", "clock"]
background = "bar"
icon_theme = "Adwaita"

[launcher]
apps = ["/usr/share/applications/firefox.desktop"]

[taskbar]
active_background = "focus"
mouse_right = "close"
mouse_scroll_up = "none"
mouse_scroll_down = "none"

[clock]
horizontal_lines = [
    { format = "%H:%M", font = "sans-serif 9" },
    { format = "%A %d %B", font = "sans-serif 7" },
]

[background.bar]   # tint2's first, used by the panel
fill = "#222222 90"
border_width = 0

[background.focus] # tint2's second, used by the active task
fill = "#3465a4 60"
border = "#729fcf 100"
```

## Behaviour that differs

- **Monitors.** By default there is one bar on every monitor, as with `panel_monitor = all`.
  Wayland has no primary monitor and no monitor numbers. A
  [`[[monitor]]`](configuration.md#monitor) section, chosen by connector name or description,
  gives a monitor another edge, size or items, or no bar (`bar = false`). For a bar on one
  monitor only, give each of the others such a section. Every bar shows the windows of all
  monitors.
- **The whole length of an edge**, on the top layer: no shorter or centred panel, no margin, no
  autohide. In a horizontal bar a task is an icon alone, `taskbar.task_size` long.
- **Desktops** need a compositor-specific channel. With the
  [labwc fork](../README.md#requirements) there is one box per workspace, without desktop names;
  anywhere else there is one list of all windows. There is no key to choose between the two.
- **Dialogs** and other child windows get no icon of their own; their parent's icon shows as
  active.
- **Too many windows:** the cells and their icons shrink. Below `task_min_size` the list is split
  into pages with a clickable `+N`.
- **No urgent state:** the window protocol has none, so nothing blinks.
- **The applications' tray menus** are drawn by specbar, styled with `[menu]`.
- **The battery** is one icon, coloured by level and charge; percentage and time are in its
  tooltip.

## Added

specbar has a [calendar](configuration.md#calendar) on the clock, a
[volume](configuration.md#volume) item and a [workspace indicator](configuration.md#workspaces)
with numbers or names. The last two are off until they are in `panel.items`. It also reads its
configuration again when you save it.

## Settings

"Fixed" means specbar always behaves as if the tint2 value given were set, and has no key. Where
tint2's usual value is another, the row says what you will notice.

Buttons are listed [below](#buttons). Executors (`execp = new` and all `execp_*`) become
[scripts](configuration.md#scriptname), with other keys. Separators (`separator = new` and all
`separator_*`) have no counterpart.

### Panel

| tint2 | specbar |
|---|---|
| `panel_items` | `panel.items`: `L` is `"launcher"`, `T` `"taskbar"`, `S` `"tray"`, `B` `"battery"`, `C` `"clock"`, `P` `"button:NAME"`. `E` (executor), `F` (free space) and `:` (separator): none |
| `panel_size` | `panel.size` for the thickness (tint2's second value for a horizontal panel, the first after `vertical`); the length is always 100% |
| `panel_margin` | none |
| `panel_padding` | `panel.padding` (first two values would be `x`, `y`) and `panel.spacing` (third) |
| `panel_background_id` | `panel.background` |
| `panel_position` | `panel.position`: `"left"` and `"right"` are tint2's `vertical` positions, `"top"` and `"bottom"` its horizontal ones; `left`, `center` and `right` along the edge: none |
| `panel_layer` | fixed: `top`. tint2's usual `bottom` lets windows cover the panel; specbar's bar stays above them |
| `panel_monitor`, `primary_monitor_first` | every monitor; [`[[monitor]]`](configuration.md#monitor) with `bar = false` leaves one out |
| `strut_policy` | fixed: `follow_size` |
| `panel_dock`, `panel_pivot_struts`, `panel_window_name` | none (X11) |
| `panel_shrink`, `autohide`, `autohide_show_timeout`, `autohide_hide_timeout`, `autohide_height` | none |
| `wm_menu` | none |
| `disable_transparency`, `font_shadow` | none |
| `mouse_effects` | fixed: on. Use the hover and pressed colours and `*_asb` keys to change them |
| `mouse_hover_icon_asb` | `panel.hover_icon_asb` |
| `mouse_pressed_icon_asb` | `panel.pressed_icon_asb` |
| `scale_relative_to_dpi`, `scale_relative_to_screen_height` | none; the output's scale is followed |

### Backgrounds and gradients

tint2 numbers its backgrounds; specbar names them (`[background.NAME]`).

| tint2 | specbar |
|---|---|
| `background_color` | `fill` |
| `border_color` | `border` |
| `background_color_hover`, `border_color_hover` | `hover.fill`, `hover.border` |
| `background_color_pressed`, `border_color_pressed` | `pressed.fill`, `pressed.border` |
| `border_width` | `border_width` |
| `rounded` | [`radius`](configuration.md#round-corners), in pixels, for all four corners; tint2's choice of corners has no counterpart |
| `border_sides` | fixed: all four (`TBLR`) |
| `border_content_tint_weight`, `background_content_tint_weight` | none |
| `gradient`, `gradient_id`, `gradient_id_hover`, `gradient_id_pressed` and related | none |

The built-in backgrounds are `box`, `active`, `task-active`, `item`, `cell` and `tooltip`
([their colours](configuration.md#backgroundname)). A table of yours with one of these names
replaces it. See [step 3](#3-colours-backgrounds) for translating ids.

### Taskbar

| tint2 | specbar |
|---|---|
| `taskbar_mode` | `multi_desktop` with the labwc fork, else one list. Not a key, so `single_desktop` cannot be chosen with the fork |
| `taskbar_background_id` | `taskbar.background` |
| `taskbar_active_background_id` | `taskbar.current_background` |
| `taskbar_padding` | `taskbar.padding` and `taskbar.spacing` |
| `taskbar_hide_if_empty` | fixed: `0`; empty workspaces keep their box |
| `taskbar_hide_inactive_tasks`, `taskbar_hide_different_monitor`, `taskbar_hide_different_desktop` | fixed: `0`; if yours were `1`, you will see more windows |
| `taskbar_always_show_all_desktop_tasks` | fixed: `1`. With tint2's usual `0`, note that a window shown on all workspaces is now in every box |
| `taskbar_name` and all `taskbar_name_*` | fixed: `0`, no desktop names. The [workspace indicator](configuration.md#workspaces) with `label = "name"` shows them |
| `taskbar_distribute_size` | fixed: the boxes are equally long. With tint2's `1` a box grew with its windows |
| `taskbar_sort_order` | fixed: `application` (by application id, then age). With tint2's `none`, note that a new window is not always at the end |
| `task_align` | fixed: from the top (`left`) |

### Tasks

| tint2 | specbar |
|---|---|
| `task_icon`, `task_text` | fixed: icon only. No titles beside the icons; they are in the tooltips |
| `task_centered` | none |
| `task_maximum_size` | `taskbar.task_size` (the length along the bar; across it a task is as wide as the box) |
| `task_padding` | `taskbar.task_padding` (the first value) |
| `task_font`, `task_font_color` and the other `task_*_font_color` | none, as there is no text |
| `task_tooltip` | fixed: on |
| `task_thumbnail`, `task_thumbnail_size` | none |
| `task_background_id`, `task_normal_background_id` | `taskbar.task_background` |
| `task_active_background_id` | `taskbar.active_background` |
| `task_iconified_background_id` | `taskbar.minimized_background` |
| `task_urgent_background_id`, `task_urgent_icon_asb`, `urgent_nb_of_blink` | none |
| `task_icon_asb`, `task_normal_icon_asb` | `taskbar.icon_asb` |
| `task_active_icon_asb` | `taskbar.active_icon_asb` |
| `task_iconified_icon_asb` | `taskbar.minimized_icon_asb` |
| `mouse_left`, `mouse_middle`, `mouse_right`, `mouse_scroll_up`, `mouse_scroll_down` | the keys of the same name in `[taskbar]`, with the actions `none`, `close`, `toggle`, `iconify`, `toggle_iconify`, `maximize_restore`. No `shade`, `desktop_left`, `desktop_right`, `next_task` or `prev_task` |

### Launcher

| tint2 | specbar |
|---|---|
| `launcher_item_app` | one entry of `launcher.apps` per line |
| `launcher_apps_dir` | none: list the files |
| `launcher_padding` | `launcher.padding` and `launcher.spacing` |
| `launcher_background_id` | `launcher.background` |
| `launcher_icon_background_id` | `launcher.icon_background` |
| `launcher_icon_size` | `launcher.icon_size` |
| `launcher_icon_asb` | `launcher.icon_asb` |
| `launcher_icon_theme` | `panel.icon_theme` (for the whole bar) |
| `launcher_icon_theme_override` | none |
| `startup_notifications` | fixed: the application gets an activation token |
| `launcher_tooltip` | fixed: on; the application's name only, not `Name (GenericName)` |

### Clock

| tint2 | specbar |
|---|---|
| `time1_format`, `time1_font` | first entry of `clock.lines`, or of `clock.horizontal_lines` in a horizontal bar |
| `time2_format`, `time2_font` | second entry of the same |
| `time1_timezone`, `time2_timezone` | `timezone` of the entry in `clock.lines`, or `clock.timezone` for all (tint2's `:America/New_York` is `"America/New_York"`) |
| `clock_tooltip_timezone` | `clock.tooltip_timezone` |
| the locale of the session (`LC_TIME`) | `clock.locale`, such as `"de_DE"`; the clock's names are English without it |
| `clock_font_color` | `clock.color` |
| `clock_padding` | `clock.padding` |
| `clock_background_id` | `clock.background` |
| `clock_tooltip` | `clock.tooltip` |
| `clock_lclick_command` | `clock.command`; the default `"calendar"` opens the built-in [calendar](configuration.md#calendar), so a `calendar` or `gsimplecal` program is not needed |
| `clock_mclick_command` | `clock.middle_command`; by default three months of the calendar |
| `clock_rclick_command` | `clock.right_command`; by default the calendar of the year |
| `clock_uwheel_command`, `clock_dwheel_command` | none |

### Tooltips

| tint2 | specbar |
|---|---|
| `tooltip_show_timeout` | `tooltip.show_delay`, in milliseconds rather than seconds |
| `tooltip_hide_timeout` | `tooltip.hide_delay`, in milliseconds |
| `tooltip_padding` | `tooltip.padding` |
| `tooltip_background_id` | `tooltip.background` |
| `tooltip_font` | `tooltip.font` |
| `tooltip_font_color` | `tooltip.color` |

### System tray

| tint2 | specbar |
|---|---|
| `systray_padding` | `tray.padding` and `tray.spacing` |
| `systray_background_id` | `tray.background` |
| `systray_sort` | fixed: `ascending` (by title) |
| `systray_icon_size` | `tray.icon_size` |
| `systray_icon_asb` | `tray.icon_asb` |
| `systray_monitor` | every bar has the tray; a `[[monitor]]` section whose `items` has no `"tray"` leaves it out |
| `systray_name_filter` | none |

### Battery

| tint2 | specbar |
|---|---|
| `battery_tooltip`, `battery_tooltip_enabled` | `battery.tooltip` |
| `battery_low_status` | `battery.low` |
| `battery_low_cmd` | `battery.low_command` |
| `ac_connected_cmd`, `ac_disconnected_cmd` | `battery.ac_connected_command`, `battery.ac_disconnected_command` |
| `battery_full_cmd` | none |
| `battery_padding` | `battery.padding` |
| `battery_background_id` | `battery.background` |
| `battery_font_color` | `battery.color`, `battery.warning_color`, `battery.critical_color` |
| `bat1_font` | `battery.font` (of the icon) |
| `bat1_format`, `bat2_format`, `bat2_font` | none: there is no text |
| `battery_hide` | fixed: `101`, shown whenever there is a battery, also a full one |
| `battery_lclick_command` | `battery.command` |
| `battery_rclick_command`, `battery_mclick_command`, `battery_uwheel_command`, `battery_dwheel_command` | none |

## Buttons

tint2's `P` items, each a `button = new` block, are [`[button.NAME]`](configuration.md#buttonname)
tables, named in `panel.items` or among the launcher's icons.

| tint2 | specbar |
|---|---|
| `button = new` | `[button.NAME]` |
| `button_icon` | `icon` |
| `button_text`, `button_font`, `button_font_color` | `glyph`, `font`, `color`: a character used as the icon, not a line of text |
| `button_tooltip` | `tooltip` |
| `button_lclick_command` | `command` |
| `button_mclick_command`, `button_rclick_command` | `middle_command`, `right_command` |
| `button_uwheel_command`, `button_dwheel_command` | `scroll_up_command`, `scroll_down_command` |
| `button_background_id`, `button_padding`, `button_max_icon_size`, `button_centered` | those of `[launcher]` |

A start button that runs a menu program can stay as it is, or open specbar's own
[application menu](configuration.md#app_menu) with `menu = "apps"` in place of `command`.

An executor (`execp`, `E`), which shows what a command prints, becomes a
[`[script.NAME]`](configuration.md#scriptname) table and `"script:NAME"` in `panel.items`. Check
that the commands of your buttons and scripts [work on Wayland](#from-x11-to-wayland).

## Side by side

**One measured configuration**, not a promise for yours: a vertical tint2 panel on the left with
launcher, one taskbar per desktop, tray, battery and clock, which specbar's built-in defaults
were modelled on. specbar began as an imitation of that panel.

<img src="images/tint2.png" width="496" alt="the top of a tint2 bar and of a specbar bar with the same windows: they differ in the shade of the minimized icon only at a glance">

tint2 (left, under Xwayland) and specbar (right) with the same windows, launcher and icons, the
pointer on the focused window ([scripts/compare-tint2.sh](../scripts/compare-tint2.sh)).

Measured on the 42 x 800 bar at scale 1, without the battery: **the boxes, borders, spacing,
background colours, the clock and the tooltip coincide**. 1.2 % of the pixels differ by more
than 4 %, all of them in icons:

| What | tint2 | specbar |
|---|---|---|
| Minimized task (`task_iconified_icon_asb = 35 0 0`) | about 12/255 lighter per channel than 35 % opacity gives, such as `#836e44` | `#776238`, the icon at 35 % over the box |
| Other tasks (`90 0 0`) | about 4/255 lighter in dark parts, such as `#292d33` | `#25292f` |
| Full icons (launcher, focused task) | `#f0b23b` for a source of `#f2b43c` | the source colour |
| Edges of scaled icons | imlib2's filter | another filter: thin lines in a small icon differ by a pixel's shade |
| Border of a launcher icon or task under the pointer | lighter (`#6c6c6c`), as tint2 also fills beneath it | the configured colour (`#545454`) |
| Battery | two lines of text, 36 px high | one icon, 25 px; the task boxes share the 11 px |
| Tooltip of a launcher icon | `Name (GenericName)` | `Name` |

The tray was not compared, as tint2's takes X11 icons only.
