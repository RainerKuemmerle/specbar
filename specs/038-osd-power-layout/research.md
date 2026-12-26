# Research: Mains power and keyboard layout on the on-screen display

## Upright, whatever `[battery] orientation`

The display has a square of three fifths of its height for the symbol, 26 pixels at the default
size. A lying battery in it is 26 by 13, where the bolt and the plug are not to be read, and it
lies beside a level bar, like a second one. The orientation is about the room on a bar.

## Mains

- `OnBattery` alone decides that there is news, and the sign: a battery's `State` follows it, at
  times a second later. On mains it is a bolt while charging and else a plug, also when full.
- UPower sends its properties one after the other and the bar reads again after each. 250 ms is
  waited from the first change of the mains: longer than UPower's burst, not noticeable.
- A later change is drawn on a display that is up, without a new time, so it cannot stay for ever.
- A machine without a laptop battery shows nothing: the display is of the battery, and there
  `OnBattery` does not change. A battery that appears with a change is only remembered.

## Commands

They ran only with the item on the bar. Asking UPower for the display alone runs none: nothing is
run that did not run before. When the item is added by a reload they look as at a start.

## A switch

labwc's fork sends one `input` event per change, `xkb_layout` or `xkb_keymap` (the set), after the
reply to a command that causes it, whatever the number of keyboards.

- News: `xkb_layout`, the same names, another one active, not the bar's own.
- **The bar's own.** It takes one message of a client per turn of its loop and sends the event
  at the end of the turn that handled the command. So a `GET_INPUTS` sent after the command's
  reply is answered after the event: whatever comes until then is the bar's.
- **A keyboard that is plugged in** takes the group to its own state, the first layout (noted in
  labwc's `seat.c`). Such an event names another keyboard than the last: with the first layout
  active it is not news. Not covered: a second keyboard of the very same identifier, which shows
  the layout; and after unplugging, which sends nothing, the first switch to the first layout may
  be missed once. Untried with real keyboards.
- A layout per window (`layoutScope`) is a change like any other and is shown.
