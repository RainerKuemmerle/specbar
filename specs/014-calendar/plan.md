# Implementation Plan: Calendar

**Spec**: [spec.md](spec.md) | **Research**: [research.md](research.md) | **Keys**:
[contracts/config.md](contracts/config.md) | **Checks**: [quickstart.md](quickstart.md)

## Summary
A grab popup beside the clock, as the tray menus are, showing a scene built by a part without
Wayland; the date of a clicked day goes to the clipboard.

## Technical Context
Rust, existing loop and popups. One new dependency, `pure-rust-locales` (research.md). Tests:
unit tests for dates and layout, the fake compositor for the protocol, the headless rig for looks.

## Constitution Check
- I Lean: no new timer for midnight; the feedback mark and clipboard deadlines are one-shot.
  Nothing exists while the calendar is closed, except a clipboard source after a copy. One new
  dependency, justified.
- II Robust IPC: offers are destroyed unread; receivers are bounded and cannot stall the loop.
- III Upstream: core protocols only (`wl_data_device`, `xdg_popup`).
- IV Tests with the change. `unsafe`: none.

## Structure
```
src/locale.rs            names and first weekday of a locale; translating a format
src/calendar/mod.rs      dates: months, the 6 x 7 grid, week numbers
src/calendar/view.rs     the scene, its size and what can be clicked
src/clipboard.rs         writing the copied text to receivers without blocking
src/wayland/app/calendar.rs   the popup, input, the data device and source
```
Changed: `config.rs` (`[calendar]`, `clock.locale`, zones, `command = "calendar"`), `clock.rs`,
`app.rs`, `keyboard.rs`, `tooltips.rs`, `popup.rs` (nothing new expected).

## Design
- **State**: the shown month is `None` while it follows today, else a month; so midnight needs no
  special case. Also hover, the copied day, the bar, the scale.
- **Size**: computed once when it opens, from the widest of all month titles, weekday names,
  numbers and further clocks, so that it does not change with the month.
- **Zones**: each line, the tooltip, the calendar and each further clock has
  `Option<TimeZone>`, resolved when the file is read; `None` is the system's, which is watched as
  before.
- **Locale**: the names are copied into the configuration when it is read; the system's are read
  when the bar starts.
- **Ending**: Escape, `popup_done`, a press on a bar, the bar or output going, a menu opening.
