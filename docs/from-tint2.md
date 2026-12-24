# Coming from tint2

specbar imitates one tint2 setup: a vertical bar on the left with launcher, one taskbar per
desktop, system tray, battery and clock. It can also stand on the other edges, horizontal too. It does **not** read `tint2rc`; you write a
[specbar configuration](configuration.md). The defaults already have that setup's modules,
colours and sizes, so start from an empty file, add your `launcher.apps` and fonts, and change
what differs. [examples/tint2.toml](../examples/tint2.toml) is one user's complete setup.

## Side by side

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

## Behaviour that differs

- **One bar on every monitor.** Wayland has no primary monitor, so there is no `panel_monitor`.
  Every bar shows the windows of all monitors.
- **The whole length of an edge**, on the top layer: no shorter or centred panel, no margin. In a
  horizontal bar a task is an icon alone, `taskbar.task_size` long, and the workspace boxes share
  the free width equally.
- **Dialogs** and other child windows get no icon of their own; their parent's icon shows as
  active. Wayland does not say which dialogs are modal, so this applies to all of them.
- **Too many windows:** the cells shrink, as in tint2, but their icons shrink with them instead of
  being cropped. Below `task_min_size` the list is split into pages with a clickable `+N`.
- **Desktops** need a compositor-specific channel. With the labwc fork's IPC there is one box per
  workspace; anywhere else there is one list of all windows.
- **No `wm_menu`:** right and middle clicks on empty bar space do nothing, as a Wayland client
  cannot pass them to the compositor.
- **No urgent state:** the window protocol has none, so nothing blinks.
- **The tray** takes StatusNotifierItem icons, not the X11 tray's. Applications that only know
  the X11 tray do not appear (some have an option: `nm-applet --indicator`). The applications'
  menus are drawn by specbar, styled with `[menu]`, not by the applications as with tint2.
- **Tooltips** of launcher icons show the application's name only, not `Name (GenericName)`.
- **The battery** is one icon, coloured by level and charge, rather than tint2's two lines of
  text; percentage and time are in its tooltip.

### Buttons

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

Executors (`execp`, `E`), which show what a command prints, have no counterpart.

## Added

tint2 has no calendar; specbar has [one](configuration.md#calendar) on the clock.

tint2 has no volume module (people use an executor or a mixer in the tray). specbar has
[`"volume"`](configuration.md#volume), off until it is in `panel.items`.

tint2 has no workspace switcher of its own in this setup. specbar has
[`"workspaces"`](configuration.md#workspaces), off until it is in `panel.items`.

## Settings

"Fixed" means specbar always behaves as if the tint2 value given were set, and has no key.

### Panel

| tint2 | specbar |
|---|---|
| `panel_items` | `panel.items`: `L` is `"launcher"`, `T` `"taskbar"`, `S` `"tray"`, `B` `"battery"`, `C` `"clock"`, `P` `"button:NAME"`. `E` (executor), `F` (free space) and `:` (separator): none |
| `panel_size` | `panel.size` for the thickness (tint2's second value for a horizontal panel, the first after `vertical`); the length is always 100% |
| `panel_margin` | none |
| `panel_padding` | `panel.padding` (first two values would be `x`, `y`) and `panel.spacing` (third) |
| `panel_background_id` | `panel.background` |
| `panel_position` | `panel.position`: `"left"` and `"right"` are tint2's `vertical` positions, `"top"` and `"bottom"` its horizontal ones; `left`, `center` and `right` along the edge: none |
| `panel_layer` | fixed: `top` |
| `panel_monitor` | different: every monitor |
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
| `rounded` | none: square corners |
| `border_sides` | fixed: all four (`TBLR`) |
| `border_content_tint_weight`, `background_content_tint_weight` | none |
| `gradient`, `gradient_id` and related | none |

The backgrounds of the setup specbar imitates are built in: 1 is `box`, 2 `active`,
3 `task-active`, 5 `item`, 6 `tooltip`.

### Taskbar

| tint2 | specbar |
|---|---|
| `taskbar_mode` | `multi_desktop` with the labwc IPC, else one list. Not a key |
| `taskbar_background_id` | `taskbar.background` |
| `taskbar_active_background_id` | `taskbar.current_background` |
| `taskbar_padding` | `taskbar.padding` and `taskbar.spacing` |
| `taskbar_hide_if_empty` | fixed: `0` |
| `taskbar_hide_inactive_tasks`, `taskbar_hide_different_monitor`, `taskbar_hide_different_desktop` | fixed: `0` |
| `taskbar_always_show_all_desktop_tasks` | fixed: `1` (windows on all workspaces are in every box) |
| `taskbar_name` and all `taskbar_name_*` | fixed: `0`, no names |
| `taskbar_distribute_size` | fixed: the boxes are equally high |
| `taskbar_sort_order` | fixed: `application` (by application id, then age) |
| `task_align` | fixed: from the top (`left`) |

### Tasks

| tint2 | specbar |
|---|---|
| `task_icon`, `task_text` | fixed: icon only |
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
| `mouse_left`, `mouse_middle`, `mouse_right`, `mouse_scroll_up`, `mouse_scroll_down` | the keys of the same name in `[taskbar]`, with the actions `none`, `close`, `toggle`, `iconify`, `toggle_iconify`, `maximize_restore`. tint2's other actions: none |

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
| `launcher_tooltip` | fixed: on |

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
| `clock_rclick_command`, `clock_mclick_command`, `clock_uwheel_command`, `clock_dwheel_command` | none |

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
| `systray_monitor` | different: every bar has the tray |
| `systray_name_filter` | none |

### Battery

| tint2 | specbar |
|---|---|
| `battery_tooltip` | `battery.tooltip` |
| `battery_low_status` | `battery.low` |
| `battery_low_cmd` | `battery.low_command` |
| `ac_connected_cmd`, `ac_disconnected_cmd` | `battery.ac_connected_command`, `battery.ac_disconnected_command` |
| `battery_full_cmd` | none |
| `battery_padding` | `battery.padding` |
| `battery_background_id` | `battery.background` |
| `battery_font_color` | `battery.color`, `battery.warning_color`, `battery.critical_color` |
| `bat1_font` | `battery.font` (of the icon) |
| `bat1_format`, `bat2_format`, `bat2_font` | none: there is no text |
| `battery_hide` | fixed: `101`, shown whenever there is a battery |
| `battery_lclick_command` | `battery.command` |
| `battery_rclick_command`, `battery_mclick_command`, `battery_uwheel_command`, `battery_dwheel_command` | none |
