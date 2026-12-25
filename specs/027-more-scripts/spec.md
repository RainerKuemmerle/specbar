# Feature Specification: More example scripts

**Feature Directory**: `specs/027-more-scripts` | **Created**: 2026-12-25 | **Status**: Draft
**Input**: Roadmap M15, "Example scripts": every box.

## User Scenarios & Testing

1. **P1 Notifications (dunst).** The item shows whether do not disturb is on and how many
   notifications are waiting; a left click switches it, a right click shows the last one again,
   a middle click closes all. *Test*: a made-up `dunstctl` and signals.
2. **P2 Disk space.** Nothing until a disk is almost full; then its percentage, in the warning or
   critical colour, with all watched disks in the tooltip. *Test*: a made-up `df`.
3. **P2 Package updates.** The number of pending updates, from the lists already on disk; nothing
   when there are none. *Test*: a made-up `apt-get`.

### Edge Cases

A needed program missing; no notification daemon, another one, or one that restarts; a path that
does not exist or has spaces or quotes; wrong thresholds; `apt-get` failing.

## Requirements

- **FR-001** `notifications.sh` runs without an interval and asks `dunstctl` only when dunst says
  that something changed. With no notification daemon it shows nothing and asks nothing, so that
  it starts none.
- **FR-002** `disk.sh [PATH[:WARNING[:CRITICAL]]...]`, default `/`, 90 and 95 percent. Under every
  warning threshold it prints nothing to show.
- **FR-003** `updates.sh` only simulates an upgrade with `apt-get`: no root, no refresh, nothing
  downloaded. Security updates are counted and set the class `warning`.
- **FR-004** Each is plain `sh`, has its usage in its header, never ends with an error for an
  expected failure, and puts no unescaped outside text into its JSON.
- **FR-005** The script module is not changed.
- **FR-006** README and `docs/` say how to set them up; a screenshot with made-up data.

## Success Criteria

- **SC-001** Without notifications arriving or settings changing, `notifications.sh` runs no
  command.
- **SC-002** Each takes at most one file and eight lines of configuration to set up.

## Assumptions

- dunst 1.12 or newer, which announces its pause state and counts with `PropertiesChanged`, and
  `gdbus` (GLib) to hear it.
- apt only. `pacman` and `dnf` are left out: they cannot be tried here.
- After an upgrade the update count is old until the next run; a click runs it again.
