# Feature Specification: Keyboard layout

**Feature Directory**: `specs/023-keyboard-layout` | **Created**: 2026-12-24 | **Status**: Draft
**Input**: Roadmap M12.5, "Keyboard layout". The maintainer: "Extend the IPC interface. Stay close
to sway's one."

## User Scenarios & Testing

1. **P1** With the layouts `eu,de` the bar shows `EU`. The user switches with the keyboard, the bar
   shows `DE` at once. Testable alone: compositor side and display.
2. **P1** A click on the item selects the next layout; the wheel selects the next or the previous.
3. **P2** The pointer rests on the item: a tooltip has the layout's full name.
4. **P2** The short name is not what the user wants: the configuration sets it.

Acceptance: with one layout, without a keyboard, with a labwc whose IPC knows nothing of layouts
(the fork before this feature, or plain labwc) the item is not there and nothing else changes: the
window list and workspace boxes work as before.

### Edge cases

No keyboard; a keymap with four layouts; a layout without a name or one the XKB rules do not know;
the same layout twice with different variants; a keymap changed by `labwc --reconfigure`; a layout
per window (`layoutScope`); virtual keyboards; a fast wheel; a compositor that answers slowly, sends
nonsense or goes away.

## Requirements

### Compositor (the labwc fork), close to sway's IPC

- **FR-001** A client can ask for the keyboards (`GET_INPUTS`): identifier, name, type, the names of
  their layouts, the active one's number and name. Only physical keyboards are listed.
- **FR-002** A client can subscribe to `input`. It receives one event for each actual change of the
  active layout (`xkb_layout`) or of the keymap (`xkb_keymap`), whatever caused it: a key, the layout
  of another window, `--reconfigure`, a command. Keys and modifiers that change no layout send none.
- **FR-003** `RUN_COMMAND` accepts `input type:keyboard xkb_switch_layout <index>|next|prev` and
  refuses everything else, with replies formed as sway's.
- **FR-004** Virtual keyboards neither appear nor change the layout.
- **FR-005** `window` events reach only clients that asked for them; `GET_TREE` and the success
  string of `SUBSCRIBE` are unchanged.
- **FR-006** Differences from sway are listed in the source.

### Bar

- **FR-007** Item `keyboard-layout`, off by default, shows the short name of the active layout.
- **FR-008** The short name is the XKB name of the layout in capitals (`EU`, `DE`, `US`), found from
  the full name in the XKB rules. `[keyboard_layout.names]` replaces it, by full name or XKB name.
- **FR-009** The tooltip has the full name.
- **FR-010** Left click: next layout. Wheel down: next, wheel up: previous. A fast wheel never has
  more than one command waiting for an answer and one further step noted.
- **FR-011** The item is absent with fewer than two layouts, while no physical keyboard has been seen,
  without the IPC or `input` support, and while the connection is lost.
- **FR-012** It is updated by events only; the bar never polls and has one IPC connection.
- **FR-013** It works on all four edges, at fractional scales and on every output, with theme colours
  and the usual hover and press states.
- **FR-014** Everything received is bounded and checked; nonsense is ignored or ends the connection,
  never the bar.

## Success Criteria

- **SC-001** A switch shows on the bar within 100 ms.
- **SC-002** Idle wakeups with the item shown equal those without it; the default panel is
  pixel-identical to before.
- **SC-003** Against both older compositors the windows and workspace boxes behave as before.

## Assumptions

- The layouts are those of the compositor's keyboard; all physical keyboards share them.
- A keyboard plugged in later is announced (`xkb_keymap`) and the item appears. A keyboard
  unplugged after start leaves the last layout shown: the compositor has no event for it
  in this feature (sway's `added` and `removed` are not implemented).
- The XKB rules names are English, as sway's `xkb_layout_names` are.
