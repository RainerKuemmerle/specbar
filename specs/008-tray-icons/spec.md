# Feature Specification: System tray icons and actions

**Created**: 2026-12-23 | **Status**: Implemented features are ticked in tasks.md | **Input**:
roadmap M6, first half. Menus are [009](../009-tray-menus/spec.md).

## User Scenarios & Testing

### User Story 1 - See the tray (P1)

Applications that run in the background (network, cloud sync, password store) show their icon in
the bar, between the taskbar and the clock, as in tint2, on every monitor.

**Independent test**: start an application with a tray icon in the headless rig; its icon appears,
follows changes and goes when the application ends.

1. **Given** no tray application, **then** the tray is an empty box of 11 px, as tint2 draws it.
2. **Given** two applications, **then** their icons are 24 px, stacked, ascending by title.
3. **Given** an icon that changes, or asks for attention, **then** the bar shows the change at once.
4. **Given** an application that exits or crashes, **then** its icon disappears.
5. **Given** another tray (waybar) already running, **then** both show the same items; when the
   other one ends, specbar carries on alone.

### User Story 2 - Act on an icon (P1)

Left, middle and right click and the wheel reach the application.

1. Left click asks the application to activate; one that only has a menu, or cannot be
   activated, is asked for its menu.
2. Middle click asks for the secondary action, right click for the menu, the wheel is passed on.
3. A window that the application opens in response can take the focus.

### User Story 3 - Tooltip (P2)

Resting on an icon shows the application's title, and description if it gives one, as other
tooltips of the bar do.

## Edge Cases

- An application that does not answer, answers nonsense, sends huge or inconsistent images,
  registers twice, or registers very many items: the bar stays responsive and does not crash.
- No session bus: the bar runs without a tray, without a box, and says so once.
- The bus connection is lost: the icons go, and the bar reconnects with a growing delay.
- Monitors plugged or unplugged: each bar shows the same tray.
- More icons than fit: the tray takes what it needs from the taskbar; what does not fit on the
  bar is cut off.

## Requirements

- **FR-001** The bar MUST host StatusNotifierItem icons, and act as the watcher while no other
  program does, taking over when that one goes.
- **FR-002** Items registered by bus name, by object path or both MUST work, once each.
- **FR-003** The icon MUST come from the attention icon while the item asks for attention,
  otherwise its icon; by theme name (the item's own theme directory first, then the configured
  theme) or else from its pixel data. An overlay icon is drawn over the lower right quarter.
- **FR-004** Items whose status is Passive MUST be hidden.
- **FR-005** Items MUST be sorted ascending by title, without regard to case.
- **FR-006** Actions as in User Story 2. The position passed is that of the pointer on the bar's
  output; wheel notches are passed one each, positive downwards, as waybar does.
- **FR-007** The tooltip is the item's ToolTip title and description, else its Title, with markup
  removed, bounded and cleaned as all tooltips.
- **FR-008** Everything from the bus is untrusted and bounded: items (64), string lengths, image
  sides (512 px), image bytes, directory searches and file sizes.
- **FR-009** An item that does not answer MUST NOT delay anything else.
- **FR-010** Without tray events the bar MUST NOT wake up.
- **FR-011** `[tray]` configures background, icon background, padding, spacing, icon size and icon
  adjustment; "tray" is a panel item, and part of the default items.

## Success Criteria

- An icon appears, changes and disappears within a second of the application doing so.
- No input from the bus can end or stall the bar.
- Idle wakeups stay at the clock's one a minute.
- Geometry matches tint2 to the pixel: 11 px empty, 36 px with one icon, 61 px with two.

## Assumptions

- Passive is hidden: tint2 (X11 embedding) has no such state, and the library that most of these
  applications use hides the icon there when it becomes passive.
- Tray icons have no hover effect, as in tint2 (the icon background is configurable).
- tint2's `systray_name_filter`, other sort orders and `systray_monitor` are not offered.
- Only the session bus named by `DBUS_SESSION_BUS_ADDRESS`, or `$XDG_RUNTIME_DIR/bus`, is used.
- Horizontal wheel movement is not passed on (the bar does not read it).
