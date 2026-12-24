# Research: Palette and themes

## Palette values
Catppuccin `palette.json` 1.8.0, commit `07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd`, MIT.

## Roles
One role per default colour that differs, so that the default theme stays exact:
`text subtext muted dimmed surface border pressed pressed-border selected selected-border
highlight highlight-border accent active active-border grid good warning critical weekend`.
Roles carry their opacity; only the hover and pressed steps of `item` and `cell` override it.

## Catppuccin mapping and contrast
Surfaces are 95 % opaque: at 85 % a light flavour over a black window, or a dark one over a white
window, loses too much. Over black and white (WCAG ratio, worst case):

| role | dark flavours | Latte |
|---|---|---|
| text | `text` (5.4) | `text` (5.4) |
| subtext, muted | `subtext0` (3.7) | `subtext1` (4.3), `subtext0` (3.4) |
| dimmed (disabled) | `overlay1` (2.4) | `overlay1` (2.2) |
| selected | `surface0` | `crust` |
| active | `accent` at 20 % (3.5 with text, worst accent) | same (4.0) |
| good, warning, critical | `green`, `yellow`, `red` (3.1) | darkened, below; `red` |

Latte's green, yellow and peach are under 2.5:1 on a light bar. The theme mixes them toward black:
good `#338022` (green, 20 %), warning `#9c6314` (yellow, 30 %).

## Light themes and hover
`hover_icon_asb` brightens. On a light bar that fades the dark glyphs, so a light theme's default
darkens by the same amount. Rejected: a theme key for it (themes set colours).

## Where names are resolved
Rejected: a palette in a thread-local during deserializing (hidden state, no line numbers).
Chosen: read a `ColourRef` with its span, resolve afterwards.
