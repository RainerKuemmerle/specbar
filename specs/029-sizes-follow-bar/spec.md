# Feature Specification: Sizes that follow the bar

**Feature Directory**: `specs/029-sizes-follow-bar` | **Created**: 2026-12-25 | **Status**: Draft
**Input**: Roadmap M17: `size` alone is enough for a thicker or thinner bar.

## User Scenarios & Testing

1. **P1 One number.** A user sets `[panel] size` and nothing else; icons, text, cells and the space
   around them grow or shrink with the bar. *Test*: bars of 24, 32, 56 and 72, vertical and
   horizontal, look like the bar of 42, larger or smaller.
2. **P1 Set sizes stay.** A size written in the configuration is used as it is, at every `size`.
   *Test*: set `icon_size = 24` and `size = 72`.
3. **P1 Nothing changes at 42.** *Test*: the old and the new program draw the same pixels.
4. **P2 Another family only.** A font without a size (`"UbuntuMono Nerd Font Mono"`) follows the
   bar. *Test*: the same, at two sizes.
5. **P2 Per monitor.** A `[[monitor]]` section with another `size` follows that size, also after the
   file is changed while the bar runs.

### Edge Cases

A very thin or very thick bar; a long date in a narrow vertical bar; a size set for only one of
two related keys (`task_size` without `task_min_size`); many tasks at a large size; a font family
whose name ends in a number; a horizontal bar.

## Requirements

- **FR-001** Every length and font size of what is **on the bar** that the configuration does not
  set is its value at 42 times `size`/42, lengths rounded to whole pixels and fonts to half points:
  panel padding and spacing; launcher, tray and task list (icon and task sizes, paddings, spacing);
  the fonts and paddings of clock, battery, volume, microphone, brightness, keep-awake, keyboard
  layout and media; the indicator's cells, paddings, spacing and font; buttons' glyph fonts;
  scripts' fonts, icon size and padding. A length that is not 0 does not become 0.
- **FR-002** Popups do not follow: tooltips, tray menus, application menu, calendar, volume panel
  and script panel are read at reading distance. Nor do borders, colours, `max_lines`,
  `max_length` and delays.
- **FR-003** What the file sets is never changed.
- **FR-004** A font may be given as a family alone. It then has the default size of its place and,
  on the bar, follows it. A font whose last word is a number is a family and a size, as before.
- **FR-005** A scaled font is not smaller than 6 pt in a vertical bar and 7.5 pt in a horizontal
  one (nor than its own default).
- **FR-006** In a vertical bar other than 42, a clock line that follows the bar and is wider than
  the bar is made smaller down to 6 pt, then broken at its spaces, then made smaller down to 5 pt.
- **FR-007** At 42 every pixel is as before for every configuration that was valid before.
- **FR-008** `[[monitor]]` sections follow their own `size` and `position`, also on reload.
- **FR-009** The task list still shrinks to `task_min_size` and then pages, at every size.
- **FR-010** `examples/config.toml` still equals the defaults and pins no size that follows; the
  configuration guide says which keys follow.

## Success Criteria

- **SC-001** With only `size` set, sizes 24 to 72 show nothing cut off with the default fonts and
  a short date, on any edge, at scales 1, 1.25 and 1.5.
- **SC-002** At 42, old and new screenshots of several configurations are identical.

## Assumptions

- A configuration with another `size` than 42 that leaves sizes unset looks different after this
  change. Wanted; the documentation says so.
- Text that does not follow (a font with a size) may be cut in a thin bar, as before.
- Long words of the user's own (a long layout name, workspace names, script text) are cut as before.
- Below 24 the bar works but text may be cut.
