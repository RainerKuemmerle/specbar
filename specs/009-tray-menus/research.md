# Research: Tray menus

- **Own drawing, not a toolkit**: the scene, text and popup code exist; a toolkit would outweigh
  the bar.
- **`AboutToShow` then `GetLayout`** for the root and for each submenu as it opens: applications
  such as libdbusmenu users may fill a menu only then.
- **Grab on the first popup only** (plan.md). Escape would need a keyboard; not offered.
- **Positioning**: anchor at the right of the bar, top aligned with the item or row; the compositor
  slides the popup onto the output and flips submenus to the left at the right edge.
- **Menus higher than the output**: sized to it, scrolled by wheel and by marks at both ends.
- **Toggle marks** are drawn boxes and ●○ from the text font.
- **Icons**: `icon-data` (PNG) before `icon-name` (theme).
