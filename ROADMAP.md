# Roadmap

specbar is a status bar for Wayland in the spirit of tint2: quiet, light, set up in one file. It is
made for labwc first; [docs/compositors.md](docs/compositors.md) says what works elsewhere.

This is what is planned, in the order in which it will probably be built. There are no dates, and
the order may change. What is finished is in the [changelog](CHANGELOG.md), with the details of each
feature in [specs/](specs/), and is taken out here. What works today is under "Status" in the
[README](README.md#status).

Ideas and reports are welcome as [issues](https://github.com/RainerKuemmerle/specbar/issues).

## M26: Three months and a whole year in the calendar

A middle click on the clock opens three months, a right click the whole year; a left click opens one
month as before.

- [ ] `middle_command` and `right_command` in `[clock]`, as buttons and scripts have them. Like
      `command` they take the built-in calendar or a command: `"calendar"`, `"calendar:3"`,
      `"calendar:12"`, `""` for none. By default middle is three months and right the year
- [ ] Three months: the previous, the current and the next, side by side, today marked. Arrows, wheel
      and keys move by one month
- [ ] Twelve months: January to December of one year, the year as the title. They move by one year
- [ ] The same week numbers, weekend colours, first weekday, grid and click to copy a day as with one
      month. Days of neighbouring months are not repeated in every month: they stay empty
- [ ] The view fits the screen: the year in as many columns as there is room for (4 x 3, 3 x 4, 6 x 2),
      then without week numbers and with smaller text, before anything is cut off. Tried at 1280x720,
      at scale 1.5 and with a bar on each edge
- [ ] The further clocks of other zones once below, not under each month
- [ ] A click of another button while the calendar is open changes the view; the same button closes it
- [ ] Opening the year is not noticeably slower than one month: measured, with the memory it takes
- [ ] The left click's calendar looks as before, to the pixel
- [ ] Tests, guide, `docs/from-tint2.md`, screenshots of both views, translations if there are new
      words, changelog

## M27: Split the configuration code

`src/config.rs` is about 3,900 lines, a tenth of the code, of which about 900 are tests. Nothing
changes for users.

- [ ] `src/config.rs` becomes `src/config/`: the types that the bar uses, the defaults, the tables as
      written in the file, and reading and checking them, each in a file of its own with its tests
- [ ] The long function that builds the configuration has one part per table (`[battery]`,
      `[script.NAME]`, ...)
- [ ] A default is written in one place only, as the backgrounds are; look for others that
      are set twice
- [ ] The rest of the code still uses `config::...` as before
- [ ] Same defaults, same messages with the same line numbers: the tests pass without being changed,
      and the screenshots differ only in the clock
- [ ] Size of the program, start-up time and memory are not worse
- [ ] "Layout" in `CLAUDE.md` names the new files

## M28: Better checking of the configuration

A mistake in the file is easy to find and to correct. Today specbar stops at the first mistake; those
in the form of the file are shown with the line and a mark below it, those in the meaning (an unknown
item, background or theme) only with the line number; and a running bar reports a bad file only on
standard error, which hardly anybody sees. After M27, which splits the code this changes.

- [ ] All mistakes of a file at once, in the order of its lines, not only the first. After a syntax
      error, which leaves the rest unreadable, only that one
- [ ] Every mistake looks the same: file, line and column, the key, the line itself with a mark under
      the wrong part, and what is expected. Also in theme files, `[[monitor]]` and `[script.NAME]`
- [ ] "Did you mean": the nearest name for a mistyped key, item, background, colour or theme, and no
      suggestion where nothing is near. The long lists of possible names only without a suggestion
- [ ] `specbar --check [-c FILE]` only checks, without a bar or a compositor: status 0 or 1, for
      editors, scripts and configurations that are generated. `--info` uses the same check
- [ ] Warnings, which stop nothing: a button, script or background that nothing uses, a launcher entry,
      icon theme or font that does not exist, a setting without effect beside another one. `--check`
      shows them, and a status for "only warnings" can be asked for
- [ ] A running bar that gets a bad file keeps its settings, as today, and says so on the screen: a
      small sign on the bar with the first mistake as its tooltip, gone once the file is right
- [ ] A JSON schema of the file, made from the code or tested against it, so that editors (Taplo,
      Even Better TOML) complete keys and mark mistakes while typing; in the package and in the guide
- [ ] Colours in the output only on a terminal, and not with `NO_COLOR`
- [ ] Tests of the messages, a table of mistakes with the expected output, guide and troubleshooting,
      translations for what the bar shows, changelog

## M29: Rounded corners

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
- Titles beside the icons of the taskbar, thumbnails of windows, hiding the bar automatically,
  gradients and font shadows
