# Roadmap

specbar is a status bar for Wayland in the spirit of tint2: quiet, light, set up in one file. It is
made for labwc first; [docs/compositors.md](docs/compositors.md) says what works elsewhere.

This is what is planned, in the order in which it will probably be built. There are no dates, and
the order may change. What is finished is in the [changelog](CHANGELOG.md), with the details of each
feature in [specs/](specs/), and is taken out here. What works today is under "Status" in the
[README](README.md#status).

Ideas and reports are welcome as [issues](https://github.com/RainerKuemmerle/specbar/issues).

## M29: The mistakes of the configuration in a window

A running bar that gets a bad file shows a small sign, whose tooltip has room for the first mistake
only. A click on the sign opens a window with all of them, like the calendar.

- [ ] A click on the sign opens the window beside the bar, on any edge, and another click closes it;
      so do Escape and a click elsewhere. It never opens by itself
- [ ] Each mistake as `specbar --check` prints it: file, line and column, the key, the line with a
      mark under the wrong part, and what was perhaps meant, in a font of fixed width
- [ ] What does not fit on the screen is counted ("and 12 more"), with the command that shows all
- [ ] It follows the file while it is open: other mistakes after the next save, and it closes once the
      file is right
- [ ] Colours from the theme, the bar's own words translated; the tooltip stays
- [ ] Tests, guide with a screenshot, troubleshooting, changelog

## M30: Rounded corners

Boxes, cells and popups can have round corners, as many desktops and themes do.

- [ ] `radius` in `[background.NAME]`, in logical pixels, 0 by default: everything looks as before, to
      the pixel
- [ ] It applies wherever a background is used: boxes, launcher and task cells, workspace cells,
      tooltips, menus, calendar, panels and the on-screen display; also in theme files
- [ ] Border and fill follow the same curve, smooth at fractional scales, also see-through ones: no
      darker seam where they meet
- [ ] A radius larger than half the box makes a round end, not an error. What lies in a box (a level
      bar, a highlighted menu row, a day of the calendar) does not stick out at its corners
- [ ] The corners of popups are see-through; clicks there may still count for the popup
- [ ] Drawing takes no longer than before without a radius, and little longer with one: measured
- [ ] One example with round corners in the guide, screenshot, `docs/from-tint2.md` (`rounded`), tests,
      changelog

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
