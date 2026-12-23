# Feature Specification: Tray menus

**Created**: 2026-12-23 | **Status**: Implemented features are ticked in tasks.md | **Input**:
roadmap M6, second half: "Right click opens the app's menu, including submenus, checkboxes and
separators". Builds on [008](../008-tray-icons/spec.md).

## User Scenarios & Testing

### User Story 1 - Use an application's menu (P1)

A right click on a tray icon (or a left click, if the item is only a menu or cannot be activated)
opens the application's menu beside the bar; a click on an entry does what it says.

**Independent test**: in the headless rig, open the menu of a test item, click an entry, and see
the item receive it.

1. **Given** an item with a menu, **when** it is right clicked, **then** the menu appears beside
   the bar, wholly on the screen, at the top, middle or bottom of the bar.
2. Separators, checkmarks and radio marks, disabled entries (greyed, not clickable), icons and
   labels without their mnemonic underscores are shown; invisible entries are not.
3. **When** an entry is clicked, **then** the application is told and the menu closes.
4. **When** the user clicks anywhere else, **then** the menu closes and nothing
   else happens.
5. **Given** an item without a menu object, **then** it is asked to show its own (ContextMenu).

### User Story 2 - Submenus (P1)

Resting on an entry with a submenu opens it beside the menu; submenus nest.

### User Story 3 - A menu that changes or misbehaves (P2)

A menu that changes while open is redrawn; one whose item ends is closed; one that does not answer
opens nothing and leaves no grab behind.

## Edge Cases

- More entries than the screen holds: the menu takes the screen's height and scrolls with the
  wheel, with marks at the top and bottom that can be clicked.
- Hostile menus: thousands of entries, very deep or self-containing submenus, huge labels and
  icons, wrong types. The bar stays responsive.
- The bar's monitor is unplugged, or the compositor dismisses the menu.
- A press on the bar while a menu is open closes the menu and does nothing else.

## Requirements

- **FR-001** Menus MUST be read by `com.canonical.dbusmenu`, asking the application to prepare
  (`AboutToShow`) and telling it what is opened, closed and clicked.
- **FR-002** The menu MUST be a popup with a grab, so that a click outside dismisses it.
- **FR-003** Entries MUST be shown as in User Story 1, scenario 2.
- **FR-004** Submenus MUST open on hover, after a short configurable delay, and on click.
- **FR-005** Changes announced while a menu is open MUST be shown.
- **FR-006** Bounds: depth 8, 512 entries, labels of 200 characters, icons of 64 KiB.
- **FR-007** Without an answer within the call's time limit nothing is opened.
- **FR-008** `[menu]` configures background, entry background, padding, font, text colours and
  the submenu delay.
- **FR-009** While no menu is open, menu changes of applications MUST NOT wake the bar.

## Success Criteria

- A menu appears without noticeable delay after the click for a responsive application.
- No menu content can end or stall the bar or leave the pointer grabbed.
- Idle wakeups unchanged.

## Assumptions

- tint2 leaves tray menus to the applications (X11), so there is no reference look: menus use the
  tooltip's colours and font, with the icon items' hover highlight.
- The keyboard does not operate menus, not even Escape.
- A click that closes a menu does nothing else.
