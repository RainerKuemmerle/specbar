# Feature Specification: Calendar

**Created**: 2026-12-24 | **Status**: progress is ticked in tasks.md | **Input**: roadmap M7.6.
The reference is an external calendar window (a Qt `QCalendarWidget`); specbar takes over what it shows and does, in specbar's own look.

## User Scenarios & Testing

### User Story 1 - Look up a date (P1)

1. **When** the clock is left clicked, **then** a month view opens beside the bar next to the
   clock, within the screen: title with month and year, arrows to the previous and next month, a
   row of weekday names, six rows of seven days, and a column of week numbers.
2. Today is marked. Days of the neighbouring months are dimmed, weekends have their own colour.
3. **When** the clock is clicked again, something else is clicked, or Escape is pressed, **then**
   it closes. A press on the bar that closes it does nothing else.
4. The clock's tooltip, or any other, is not shown while the calendar is open.

### User Story 2 - Other months (P1)

1. The arrows and the wheel change the month; a click on the title goes back to today's month.
2. Keys: Left/Page Up and Right/Page Down change the month, Up and Down the year, Home returns.
3. The calendar keeps its size in every month.
4. **When** midnight of the calendar's zone passes while it is open, **then** the marked day
   moves; if it was showing today's month, it goes on showing today's month. The same holds after
   suspend, a set clock or a changed zone.

### User Story 3 - Copy a date (P2)

1. **When** a day is clicked, **then** its date is on the clipboard as `date_format` says
   (`%d.%m.%Y`), and can be pasted for as long as specbar runs or until something else is copied.
2. The day is marked and the title shows the copied text for a moment. The calendar stays open,
   as the reference does after Ctrl+C.
3. A program that asks for the clipboard and then does not read, or goes away, never stalls the
   bar.

### User Story 4 - My settings (P2)

1. Week numbers: `iso` (default), `us`, `first-full-week` or `off`.
2. First day of the week: from the locale, or a named day.
3. Time zone: the system's, or a named one, for clock lines, tooltip and calendar together; the
   tooltip, each clock line and the calendar may have their own.
4. Locale for month and weekday names, independent of the system's; weekday names short, single
   letter, long or none.
5. Weekend days, colours, fonts, grid and background.
6. An unknown time zone or locale is a configuration error naming the key.
7. Further clocks below the month, each with label, time zone and format, ticking only while the
   calendar is open.

### User Story 5 - Keep my command (P1)

1. `clock.command` defaults to `"calendar"`, the built-in one. Any other text is run as a command
   as before; `""` does nothing. Existing files keep their behaviour.

### Edge Cases

- A window that is too high for the place next to the clock is moved up to stay on the screen.
- The monitor or the bar goes away while it is open: it closes, nothing else happens.
- Years are 1 to 9999; navigation stops at the ends, days beyond are left empty.
- A zone that skips midnight changes the day at the moment of the jump.
- A compositor without popups: no calendar. Without a clipboard: clicking a day does nothing.
- No tz database (`/usr/share/zoneinfo`): a named zone is an error; the system's zone works.

## Requirements

- **FR-001** The week number of a row is that of the numbering's week which holds most of the
  row's days, so that it is right also when the first day of the week differs from the
  numbering's. `iso`: ISO 8601 (Monday, week 1 holds the first Thursday). `us`: weeks start on
  Sunday, week 1 holds 1 January. `first-full-week`: as `strftime`'s `%U`/`%W`, weeks start on the
  calendar's first day, week 1 is the first whole one in the year, days before it are week 0.
- **FR-002** `first_weekday = "auto"` and the names come from `calendar.locale`, else
  `clock.locale`, else the system's (`LC_ALL`, `LC_TIME`, `LANG`), else English.
- **FR-003** `clock.locale`, if set, also translates `%a %A %b %B %h` in the clock's lines and
  tooltip. Unset, the clock looks exactly as before (English names).
- **FR-004** The closed calendar costs nothing: no timer, no connection, no font loaded. Open,
  nothing ticks faster than the clock already does, unless a further clock shows seconds.
- **FR-005** The clipboard is served without blocking, with a bound on the number of receivers
  waiting and on how long each may take.
- **FR-006** `examples/config.toml`, the user documentation and the screenshots are updated.

## Success Criteria

- With the reference's settings written in specbar's configuration, the same month shows the same
  days, week numbers, weekday letters and highlighted days as there.
- A date is copied with two clicks: clock, day.

## Assumptions

- Closing on copy was not asked for and the reference does not: it stays open.
- The reference's `long` weekday header is included; its `locale` also sets the first weekday, as here.
- Only `%a %A %b %B %h` are translated, not `%c %x %X %p`.
- A day of a neighbouring month copies its date and does not change the month shown.
- No command line interface (`prev|next`) and no timezone list.
