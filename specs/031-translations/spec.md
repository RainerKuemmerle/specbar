# Feature Specification: Translations

**Feature**: `031-translations` | **Created**: 2026-12-25 | **Status**: Draft
**Input**: Roadmap M18.

## User Scenarios & Testing

### US1 — The bar in the user's language (P1)

1. **Given** a session with `LANG=de_DE.UTF-8`, **then** tooltips, the application menu (categories,
   session entries, search), the volume panel and the application names are German.
2. **Given** `language = "fr"` in the configuration, **then** they are French, whatever the locale.
3. **Given** a running bar, **when** `language` changes in the file, **then** the bar follows.
4. **Given** a language without translation, or `C`, **then** every word of the bar is English and
   looks as before, pixel for pixel.

### US2 — Translators add or fix a language (P2)

1. **Given** a new plain file in `translations/`, **then** a rebuild speaks that language; no Rust
   is edited.
2. **Given** a file that misses an entry, **then** that text is English and the tests name it.
3. **Given** the English file, **then** a translator finds each text with a note of where it
   appears.

### US3 — Example scripts speak the language (P2)

1. **Given** a script run by the bar in German, **then** its tooltip and panel words are German,
   weekdays too.
2. **Given** a script run by hand, or a copy used with an older bar, **then** its output is as
   today.

### Edge Cases

- `LC_ALL=C.UTF-8` with `LANGUAGE=de`: English, as GNU programs do.
- `de_AT` uses `de`, `pt_BR` uses `pt`; a territory never needs a file of its own.
- Counts in Polish: 1, 2–4, 5–21, 22–24, 112 take the right form.
- Longer words than English in the narrowest and widest places: nothing overlaps or is lost
  except where a text is already cut with an ellipsis.
- A translation with quotes or backslashes does not break a script's JSON.
- Text from outside (application, device, player and layout names, tray menus, the user's own
  labels) is never translated. Application names use the `.desktop` file's own translations.

## Requirements

- **FR-001**: Languages: `en` (source and fallback), `de`, `fr`, `es`, `it`, `pt` (European),
  `nl`, `pl`.
- **FR-002**: Every text of the bar's own that a user can see is translated: tooltips, application
  menu, volume panel, and the words and formats of the shipped example scripts, forecast panel
  included.
- **FR-003**: Messages on standard error, documentation and configuration keys stay English. The
  tooltip of a failed script is a tooltip and is translated; the script's name in it and a reason
  given by the system are not.
- **FR-004**: One plain file per language. English holds each entry's text and where it appears.
  Entries have stable keys and named placeholders.
- **FR-005**: Counted texts have the plural forms of the language (CLDR's categories for whole
  numbers).
- **FR-006**: Top-level key `language`: `""` (default, the session's), or a code such as `"de"` or
  `"pt_BR"`. A code without a translation gives English; a value that is no code is a
  configuration error, as other bad values.
- **FR-007**: Without `language`: the first of `LC_ALL`, `LC_MESSAGES`, `LANG` that is set; `C` and
  `POSIX` are English. Else the first entry of `LANGUAGE` with a translation wins over it.
- **FR-008**: A missing or broken translation never stops the bar; what is missing is English.
- **FR-009**: Month and day names: `clock.locale` and `calendar.locale` win, as before. Without
  them, an English bar is as before (clock English, calendar by `LC_TIME`). A bar in another
  language takes the names of `LC_TIME` if it came from the session, and of the language if
  `language` set it, on the clock and in the calendar.
- **FR-010**: Application names, generic names and keywords of `.desktop` files follow the bar's
  language. A session language without translation still selects them, as before.
- **FR-011**: Scripts get the language and their words from the bar through the environment.
  Without them the example scripts print exactly what they print today. A script copied alone
  keeps working.
- **FR-012**: The test suite fails for a missing or unknown key, a missing or unknown
  placeholder, a missing or extra plural form, and control characters.
- **FR-013**: No new wakeups; start-up time and memory do not rise noticeably.
- **FR-014**: Documentation says the translations are machine-made, that German awaits the
  maintainer's review and that no native speaker has checked the others.
- **FR-015**: A script in the repository makes review tables from the files.

## Key Entities

- **Translation file**: language code, the locale of its day names, its plural rule, and entries.
- **Entry**: key, text or plural forms, and in English the place where it appears.

## Success Criteria

- **SC-001**: In English every surface is identical, pixel for pixel, to the version before.
- **SC-002**: In German, French and Polish every popup and tooltip is readable at scale 1 and 1.5
  on a vertical and a horizontal bar.
- **SC-003**: Start-up time and idle memory differ from the version before by less than the
  spread between runs.
- **SC-004**: A language added as a file alone appears in the bar and in the review table.

## Assumptions

- Short figures on the bar itself (`38%` of a script, the weather's `12°`) stay compact in every
  language; percent signs are translated in tooltips and panels.
- Units `h`, `min`, `km/h`, `m/s`, `mph`, `GiB`, `°C` stay unless a language writes them otherwise.
- The calendar's title and the clock's formats are the configuration's; only names follow.
- FR-009 is a choice the maintainer may want to change: the alternative keeps the clock's names
  English until `clock.locale` is set.
