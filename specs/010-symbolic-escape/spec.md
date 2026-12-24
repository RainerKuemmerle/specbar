# Feature Specification: Symbolic icons, and Escape closes a menu

**Created**: 2026-12-24 | **Status**: Implemented features are ticked in tasks.md | **Input**: the
two items left of roadmap M6. Builds on [009](../009-tray-menus/spec.md).

## User Scenarios & Testing

### User Story 1 - Icons that only exist as symbolic (P1)

Many themes (Adwaita among them) have some icons only as `NAME-symbolic`: a dark grey shape, made to
be coloured by whoever draws it. Asking for `NAME` shows that shape in the bar's text colour.

1. **Given** a theme with only `NAME-symbolic`, **when** a launcher, tray item, window or menu
   entry asks for `NAME`, **then** that icon is shown, in the text colour of where it is drawn.
2. **Given** `NAME` exists anywhere in the theme chain, **then** it is used, not the symbolic one.
3. A name that ends in `-symbolic` is recoloured the same way.
4. Parts marked `warning`, `error` or `success` keep a colour of their own.
5. In a menu the icon has the menu's text colour, and is dimmed for a disabled entry.

### User Story 2 - Escape closes a menu (P1)

1. **Given** an open menu, **when** Escape is pressed, **then** the deepest level closes: a submenu
   first, the whole menu when no submenu is open.
2. **While** no menu is open, keys go to the focused window as without the bar.
3. **After** a menu closed, typing reaches the window that had the keyboard before.

## Edge Cases

- A seat without a keyboard, or one plugged in while a menu is open.
- Keys other than Escape do nothing.

## Requirements

- **FR-001** `NAME-symbolic` MUST be used only after `NAME` fails in the whole theme chain,
  including loose files and pixmaps.
- **FR-002** Symbolic icons MUST be drawn in the configured colour, keeping their transparency.
- **FR-003** A cached icon MUST never be reused for another colour.
- **FR-004** The bar's surfaces MUST NOT ask for the keyboard; it has it only through a menu's grab.
- **FR-005** Keyboard handling MUST be usable by later popups (the calendar of M7.6).

## Success Criteria

- No icon of the launcher, tray, tasks or menus is shown dark grey on the dark bar.
- A menu can be left with the keyboard, and no key is ever lost outside a menu.

## Assumptions

- The launcher, tray and taskbar have no text colour of their own: one new key,
  `panel.symbolic_icon_color`, by default the clock's `#e7e7e7 80`. Menus use `menu.color`.
- Escape is the key at the usual place (evdev code 1). A keymap that puts Escape on another key
  (such as Caps Lock) is not followed.
- Icon pixels that an application sends are shown as they are.
