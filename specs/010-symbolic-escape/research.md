# Research

## Keyboard focus for a menu

- labwc (`src/layers.c`, `handle_popup_commit`) gives the keyboard to a popup of a layer surface
  that asked for a grab, whatever the layer surface's keyboard interactivity is, and gives it back
  to the topmost window when the popup goes. So the layer surfaces stay at interactivity `none`,
  which is what keeps the bar from ever taking the keyboard without a menu.
- Only the first menu popup grabs, so submenus keep the focus on it.
- The client only has to take `wl_keyboard` from the seat.

## Escape without xkbcommon

The key event is the evdev code; Escape is 1. Following the keymap would need xkbcommon (a C
library) or a parser of the keymap text, to serve only a remapped Escape. Not worth it; noted as a
limit.

## One level or all

One level, as GTK menus do.

## Recolouring

usvg's injected style sheet cannot beat a `style=` attribute and `!important` class rules in one
pass (the first important declaration wins). So the sheet only paints the classes `warning`,
`error` and `success` with marker colours (pure red, green, blue), and the rendered pixels are then
recoloured: a marker pixel gets the class colour (Adwaita's), every other pixel the given colour,
each keeping its alpha. This works for any fill, stroke or PNG.
