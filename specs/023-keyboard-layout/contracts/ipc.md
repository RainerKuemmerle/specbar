# IPC additions of the labwc fork

Framing as before (`labwc-ipc`, length, type). Unknown fields and events are ignored by the bar.

| Type | Name | Request | Reply |
|---|---|---|---|
| 0 | `RUN_COMMAND` | `input type:keyboard xkb_switch_layout <index>\|next\|prev` | `[ { "success": true } ]` |
| 2 | `SUBSCRIBE` | `["input"]`, `["window"]` or both | `{"success": true}`, else `{"success": false}` |
| 100 | `GET_INPUTS` | empty | array of keyboards |
| 0x80000015 | `input` event | | `{"change": "xkb_layout"\|"xkb_keymap", "input": keyboard}` |

A keyboard: `identifier`, `name`, `type` (`"keyboard"`), `xkb_layout_names` (strings or null),
`xkb_active_layout_index`, `xkb_active_layout_name`.

An index past the last layout, and any switch without a keyboard, succeeds and does nothing.

Refused command: `[ { "success": false, "parse_error": true, "error": "Unknown/invalid command" } ]`.
Bad argument of `xkb_switch_layout`: `parse_error` false and sway's message.

The bar sends `["window"]` and `["input"]` as two subscriptions: a compositor that does not know
`input` refuses a list that contains it.

## How the bar knows that a compositor has them

A subscription to `input` that succeeds is not enough. An earlier IPC of the fork (before
`a9bbdff8`, which the installed labwc of the development machine is built from) accepts it and
answers `GET_INPUTS`, but sends no `input` events. So the bar then sends
`input type:keyboard xkb_switch_layout 999`, which this contract makes a successful no-op, and
asks for the inputs only if it succeeds.
