# Feature Specification: App menu

**Feature Directory**: `specs/022-app-menu` | **Created**: 2026-12-24 | **Status**: Draft
**Input**: Roadmap M12, "App menu".

## User Scenarios & Testing

1. **P1** A click on a button opens a menu of the installed applications by category; a click on
   a category opens its applications, a click on an application starts it.
2. **P1** The user types a few letters and sees the matching applications, moves with the arrow
   keys and starts one with Enter; Escape steps back and closes.
3. **P2** An application installed or removed while the bar runs appears or disappears.
4. **P2** The menu ends with lock, log out, suspend, restart and shut down, for those the user
   has given a command for.

Acceptance: a second click on the bar, a click elsewhere or Escape closes the menu. A button with
a `command` behaves as before. A configuration without a menu button shows no change.

### Edge cases

No applications found; hundreds of them; a `.desktop` file that is huge, unreadable or nonsense;
a missing data directory that appears later; names in other scripts; a menu higher than the
output; configuration reload, monitor removal or a change on disk while open.

## Requirements

- **FR-001** `menu = "apps"` in a `[button.NAME]`, instead of `command`, makes its left click
  open the menu. The button stands in the launcher or in a box of its own, as any button does.
- **FR-002** The applications are those of the `.desktop` files in the XDG data directories. Of
  two files with one id the earlier directory's counts, also when it says to hide the entry or
  is broken. Left out: `NoDisplay`, `Hidden`, `OnlyShowIn`/`NotShowIn` not met by
  `XDG_CURRENT_DESKTOP`, a failing `TryExec`, other types than `Application`, no usable `Exec`.
- **FR-003** Names, generic names and keywords are shown and searched in the user's language
  where the file has it.
- **FR-004** Files over 1 MiB, more than 4096 files and overlong strings are cut off or skipped.
- **FR-005** Each application stands in one category: Accessories, Development, Education,
  Games, Graphics, Internet, Multimedia, Office, Science, Settings, System or Other, from its
  `Categories`. Empty ones are not shown. Entries are sorted by name.
- **FR-006** Categories open as submenus (click, resting pointer, Right or Enter). A level higher
  than the room scrolls with the wheel, its arrows and the keys, and stays on the output.
- **FR-007** Typing replaces the categories by the matching applications: every word typed is in
  the name, generic name or keywords, case ignored. Matches at the start of the name come first.
  At most 200 matches are listed. The menu keeps its size while searching. Session entries are
  not found by typing.
- **FR-008** Keys: Up, Down, Page Up, Page Down, Home, End move; Enter starts or opens; Right
  opens; Left closes a submenu; Backspace deletes; Ctrl+U clears; Escape closes a submenu, else
  clears the search, else closes the menu. Characters come from the user's keyboard layout,
  including Shift, AltGr and dead keys. A held key repeats as the compositor says.
- **FR-009** An application starts as from the launcher: detached, with an activation token,
  `Exec` field codes resolved, in `Path`; `Terminal=true` ones in `launcher.terminal`.
- **FR-010** A change of the application directories is taken up while the bar runs, also in
  an open menu, without polling.
- **FR-011** `[app_menu]` has `lock_command`, `logout_command`, `suspend_command`,
  `restart_command` and `shutdown_command`; each given one adds an entry at the end that runs it
  with `sh -c` at once. None by default.
- **FR-012** The menu looks as `[menu]` (tray menus) says, so it follows the theme; `[app_menu]`
  has its `width`. It works on every edge, on any monitor and at fractional scales.
- **FR-013** Nothing is read before the first opening; a closed menu causes no wakeups.
- **FR-014** The bar keeps answering while icons load.

## Success Criteria

- **SC-001** With 500 applications the menu is on the screen within 100 ms of the click (release
  build), later openings within 30 ms.
- **SC-002** Idle wakeups with the menu closed equal those before.
- **SC-003** The default bar is pixel-identical to before; tray menus behave as before.

## Assumptions

- Category names are English: there is no translation of specbar's own words.
- Search compares letters as written: `u` does not find `ü`.
- Input methods (for CJK and others that compose outside the keymap) are not supported.
- No confirmation before a session command; whoever wants one puts it into the command.
- The menu opens by a click only; a keyboard shortcut of the compositor cannot open it.
- Desktop entry actions ("New window") are not listed.
