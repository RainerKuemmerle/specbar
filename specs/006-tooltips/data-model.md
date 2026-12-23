# Data model: Tooltips

**Hover** (pure): `shown: Option<item>`, `pending: Option<Option<item>>`.

| wanted | shown | result |
|---|---|---|
| item | some | shown = item, at once |
| item | none | after `show_delay` (at once if 0) |
| none | some | after `hide_delay` (at once if 0) |
| dismissed | any | none, at once |

*wanted* is the item under the pointer that has a text. Dismissed by a button press, the wheel or
`popup_done`; ends at the next pointer enter or motion without a button held.

**Popup** (per bar, at most one in the whole app): surfaces, what it shows, placement, and
`configured` / `awaiting token`; it draws only when configured and no newer reposition is in flight.

**Prepared text**: at most 1024 characters, only `\n` as control; wrapped to at most 16 lines of
at most 540 logical pixels; a line knows whether its paragraph is right-to-left.
