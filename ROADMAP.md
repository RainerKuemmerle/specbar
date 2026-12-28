# Roadmap

specbar is a status bar for Wayland in the spirit of tint2: quiet, light, set up in one file. It is
made for labwc first; [docs/compositors.md](docs/compositors.md) says what works elsewhere.

This is what is planned, in the order in which it will probably be built. There are no dates, and
the order may change. What is finished is in the [changelog](CHANGELOG.md), with the details of each
feature in [specs/](specs/), and is taken out here. What works today is under "Status" in the
[README](README.md#status).

No milestone is open at the moment.

Ideas and reports are welcome as [issues](https://github.com/RainerKuemmerle/specbar/issues).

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
