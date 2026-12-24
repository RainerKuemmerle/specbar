# Feature Specification: Comfort

**Feature**: `018-comfort` | **Created**: 2026-12-24 | **Status**: Draft

**Input**: roadmap M10: configuration reload, per-monitor settings, restart after a crash, a Debian
package.

## User Scenarios & Testing

### US1: Change a setting without a restart (P1)

The user saves the configuration file and the bar follows.

1. **Given** a running bar, **when** the file is saved (in place or by rename), **then** the bar
   shows the new settings within a second.
2. **Given** the file, or a directory on its path, is a symbolic link that is swapped (by
   a manager of dotfiles), **then** the new target is read.
3. **Given** a file with a mistake, **then** the old settings stay, one message names the mistake,
   and the corrected file is read.
4. **Given** a save that changes no setting, **then** nothing happens.
5. **Given** an added or removed module, **then** what it needs is started or stopped; windows,
   tray items, what was warned about the battery and running programs stay.

### US2: Different monitors, different bars (P2)

1. **Given** a section for a monitor, named by connector or by part of its description, **then**
   that monitor has its own edge, size, items, or no bar; others follow the general settings.
2. **Given** a monitor plugged in or a reload, **then** the sections apply at once.
3. **Given** a section for a monitor that is not there, **then** nothing is said.

### US3: The bar comes back after a crash (P2)

1. **Given** the bar crashes, **then** it is started again, and programs it started keep running.
2. **Given** it crashes again and again, **then** it gives up after a few tries and says so.
3. **Given** a configuration or usage error, a clean end, SIGTERM, SIGINT or the compositor going
   away, **then** it is not started again, and exit statuses are as before.

### US4: Install as a Debian package (P3)

1. **Given** a clone, **when** the package is built, **then** installing it gives the program, a
   manual page, documentation, example configurations and the licences of what is linked in.

### Edge cases

No file at start and one created later, with its directory; the file deleted and recreated; a
file half written; popups open during a reload; hundreds of reloads; a monitor's description
arriving late or changing; monitors with vertical and horizontal bars and a clock with seconds on
one of them only; SIGTERM while waiting to restart.

## Requirements

- **FR-001**: The file is watched by events; nothing is polled. An unwatched bar costs no
  wakeups.
- **FR-002**: A reload gives what a restart with the same file would, except that state listed in
  US1.5 stays. A deleted file therefore means the defaults; a file given with `-c` that is gone
  keeps the old settings and is reported.
- **FR-003**: Open tooltips, menus and the calendar close when settings change.
- **FR-004**: Further files can be watched (for the themes of M11).
- **FR-005**: `[[monitor]]` sections take `name`, `description`, `bar`, `position`, `size`,
  `items`; the first section that matches applies.
- **FR-006**: A crash is an end by a panic or by a signal that reports a fault or a kill. At most
  3 restarts within 60 seconds.
- **FR-007**: The package is built from the repository; no build output is committed.
- **FR-008**: With an unchanged configuration the bar looks as before, pixel for pixel, and wakes
  as seldom.

## Success Criteria

- **SC-001**: A save shows within 1 s.
- **SC-002**: 500 reloads leave descriptors and child processes as they were, and memory within
  1 MB of where it settled.
- **SC-003**: Restarting costs under 1 MB of private memory and no idle wakeups.

## Assumptions

- A visible sign for a broken file is left out: it would need a place in the user's layout.
- At start a broken file still ends the bar with status 1, as documented.
- A warning for a low battery may come once more after a crash: what was warned is not kept
  across processes.
- Editing a `.desktop` file is not a change of the configuration; it is read at the next change.
