# Implementation Plan: Forecast panel

**Branch**: `main` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md) |
**Contract**: [data-model.md](data-model.md)

## Summary

The script module's JSON gets an optional `panel`: a title, rows of cells, a footer. A left click
on a script item that has one, and no `command`, opens it in a grab popup as the calendar's. The
weather example fills it from the record it keeps, asking the same request for three more hourly
values.

## Technical Context

Rust, no new dependency. Parsing with `serde_json`, drawing as scene `Op`s, the popup of
`wayland/popup.rs`. Tests: unit tests of parsing and layout, the fake compositor for the popup, the
made-up `curl` for the script.

## Constitution Check

- **Lean**: nothing new is polled or timed; a closed panel is only data in the script's last output.
- **Robust IPC**: the field is untrusted: bounded and cleaned in one place, invalid parts are left
  out. It is documented and has a version (absent means 1); a bar ignores one it does not know.
- **Upstream**: standard protocols only. **Tests** ship with it. No deviation.

## Design

| Part | Where | What |
|---|---|---|
| Parsing and bounds | `src/script/panel.rs` | `Panel::parse(&Value) -> Option<Panel>`; `Output.panel` |
| Layout | `src/script/view.rs` | `view(looks, panel, room, scale, fonts) -> View { scene, size }`; no Wayland |
| Popup | `src/wayland/app/script_panel.rs` | open, follow the output, reposition on a new size, close |
| Data | `examples/scripts/weather.sh` | `panel` from the record |

**Click.** `command` set: it runs, as before. Unset, and the last output has a panel: the panel
opens. No new configuration key, so no existing configuration changes its behaviour. Someone who
wants both has middle and right click for commands.

**Looks.** Background, padding, font and colours of `[menu]`, as the volume panel has, so every
theme fits it. A glyph alone in a cell is drawn larger than one before a text: the weather's
symbols were too small to read at the latter size. A cell's class picks a colour of the script's `states`; `dimmed` is added for text
of less weight (the footer's colour). Glyphs use the family of the script's `glyph_font`, sized
with the panel's font. Calendar's own tables were not used: they are about a month's table.

**Layout.** An empty row parts blocks. In a block the columns are as wide as their widest cell; the
room left to the panel's width is shared evenly among them. Width 220 to 480 logical pixels (a
footer widens it to 360 at most before it wraps); in a
block that is too wide the widest column gives way and its text ends in `…`. Rows that would not
fit the room beside the bar are left out, the footer stays. Nothing in the panel reacts to the
pointer.

**Hours.** Five following hours as columns. They need temperature, weather code and day flag per
hour, which the request did not have: `hourly=` gets those three and `forecast_hours` goes from 6
to 9, so that five are still ahead when the record is three hours old. Same request, same data sent
about the user, same pause. A record without them shows no hours.

**Old data.** A first row in the warning colour, "Not updated for N minutes", from 30 minutes on.
After 3 hours the script shows no weather, gives no panel, and an open one closes.

**Reload.** Closes the panel, as it does the calendar and the volume panel.

**A failed run** keeps the last output, as it keeps the text, and so the panel; the weather's own
age row says how old the data is.

## Project Structure

As above, plus `tests/script_panel.rs`; `tests/weather.rs`, `scripts/screenshots.sh`, `README.md`,
`docs/configuration.md`, `CLAUDE.md`.
