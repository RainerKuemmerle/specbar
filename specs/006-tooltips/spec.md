# Feature Specification: Tooltips

**Feature directory**: `006-tooltips` (on `main`) | **Created**: 2026-12-23 | **Status**: Ready

**Input**: roadmap M5: tooltips as tint2 shows them, as one facility that later modules use.

## User Scenarios & Testing

### US1: Read what an item is (P1)

The pointer rests on a bar item; a tooltip appears beside the bar at once and goes when the
pointer leaves.

1. A task shows its window's title. A new title replaces the text while the tooltip is open.
2. A launcher icon shows the application's name in the user's language.
3. The clock shows date and time with seconds, and they advance while it is open.
4. `+N` lists the titles of the windows it stands for.
5. Empty space of a box or of the bar shows nothing.
6. Moving to another item replaces the tooltip with that item's.

### US2: Never in the way (P1)

1. The tooltip stays on the screen of its bar, also at the top and bottom ends.
2. It takes no clicks, no pointer and no keyboard.
3. A click or a turn of the wheel hides it; it returns when the pointer moves.
4. It goes with its item (window closed) and with its bar (output unplugged).

### US3: Titles cannot break it (P2)

A title that is huge, has many lines, control characters, direction overrides, markup or other
scripts gives a readable tooltip of bounded size. Markup is shown as written.

## Requirements

- **FR-001**: At most one tooltip, beside the bar under the pointer, touching the bar and centred
  on the item, moved along the bar only as far as needed to stay on the output.
- **FR-002**: Look: background `tooltip` (tint2's 6), padding 3 3, Liberation Sans 10,
  `#e7e7e7 80`; sharp at every scale. Text is left aligned; a right-to-left line is right aligned.
- **FR-003**: Delays before showing and hiding are configurable, 0 by default. While one is
  shown, another item's replaces it at once.
- **FR-004**: Background, padding, font, colour, delays and the clock's tooltip format are
  configurable. An empty format gives the clock no tooltip.
- **FR-005**: Text is wrapped at words (longer words anywhere) at 540 logical pixels. At most
  1024 characters and 16 lines are shown, cut text ending in `…`. Newlines break lines, tabs
  become spaces, other control characters and direction formatting characters are removed. A text
  that is empty after this gives no tooltip.
- **FR-006**: Characters the font lacks come from other installed fonts; emoji in colour.
- **FR-007**: Without a tooltip there are no timers and no surfaces. With the clock's open the bar
  wakes once a second if its format shows seconds, else as before.
- **FR-008**: A compositor without the popup protocol gets a bar without tooltips.
- **FR-009**: Modules provide only the text; placement, drawing and updating are shared.

## Success Criteria

- **SC-001**: In the headless rig the tooltip's position matches tint2's within 2 pixels, and its
  size within 4, for one line of Latin text.
- **SC-002**: No screenshot shows a tooltip off screen, on a neighbouring output or of an item
  that is gone.
- **SC-003**: Idle wakeups after a tooltip was shown equal those before.

## Assumptions

- tint2 17.0.1, measured in the rig: tooltip flush with the panel, centred on the item; titles
  wrap near 545 px; hidden by a button press or the wheel until the pointer moves.
- tint2 shows `Name (GenericName)` for launchers. The roadmap asks for the application's name, so
  only `Name` is shown.
- tint2 has no `+N`; listing the hidden titles is our choice.
- Line height is that of the configured font for every line; tint2 (Pango) grows lines with
  other scripts by a few pixels.
- Direction formatting characters are removed, so a title cannot reorder what is around it;
  right-to-left scripts still display right to left.
- Menus (M6) are not built; the popup placement is written so that they can use it.
- The 540 px wrap width assumes outputs of at least 600 logical pixels; on a narrower one a long
  tooltip would cover the bar.
