# Roadmap

specbar is a status bar for Wayland in the spirit of tint2: quiet, light, set up in one file. It is
made for labwc first; [docs/compositors.md](docs/compositors.md) says what works elsewhere.

This is what is planned, in the order in which it will probably be built. There are no dates, and
the order may change. What is finished is in the [changelog](CHANGELOG.md), with the details of each
feature in [specs/](specs/), and is taken out here. What works today is under "Status" in the
[README](README.md#status).

Ideas and reports are welcome as [issues](https://github.com/RainerKuemmerle/specbar/issues).

## M31: Several items in one box

Items that belong together, such as the tray, the volume and the clock, can share one box instead of
having one each.

- [ ] `[group.NAME]` with a list of `items`, placed with `"group:NAME"` in `panel.items`, also in the
      `items` of a `[[monitor]]`. Any item can be in it, buttons and scripts too, but not the taskbar,
      which fills the bar, nor another group
- [ ] `background`, `padding` and `spacing` for the group, round corners included. The items in it
      are drawn without boxes of their own; the cells inside them, such as tray icons, stay
- [ ] Clicks, wheel, tooltips and popups of each item work as outside a group, and the one under the
      pointer or pressed is marked, not the whole box
- [ ] An item with nothing to show takes no space in the group, and a group with nothing to show is
      not drawn
- [ ] On every edge of the screen, at fractional scales and with sizes that follow the bar. Without
      a group everything looks as before
- [ ] Mistakes and warnings: a group that is missing, empty, unused or holds what it cannot, and an
      item that is on the bar twice through a group; the schema
- [ ] Tests, guide with an example and a screenshot, `docs/from-tint2.md`, changelog

## Known gaps

- **Urgent windows** are not marked. The window protocol has no such state, and labwc focuses a
  window that asks for attention instead of marking it.
- **Tray icons of X11 only** are not shown: the tray speaks StatusNotifierItem. Some applications
  have an option for it, and there are external bridges.
- **A click on the empty bar** cannot be handed to the compositor (tint2's `wm_menu`), as Wayland has
  no way to do so.

## Not planned

- Reading a `tint2rc`: [docs/from-tint2.md](docs/from-tint2.md) maps its settings instead
- Titles beside the icons of the taskbar, thumbnails of windows, gradients and font shadows
