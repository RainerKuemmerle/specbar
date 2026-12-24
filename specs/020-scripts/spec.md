# Feature Specification: Script module

**Feature Directory**: `specs/020-scripts` | **Created**: 2026-12-24 | **Status**: Done
**Input**: Roadmap M11, "Script module".

## User Scenarios & Testing

1. **P1** A script's output is on the bar, run on an interval or kept running, with text, picture,
   tooltip and a colour for its state. CPU, memory and temperature come as examples.
2. **P1** A script that hangs, floods, fails or ends cannot disturb the bar, runs once however
   many monitors there are, and leaves no process behind.
3. **P2** Clicks and the wheel run commands. JSON written for waybar's custom modules works.

## Requirements

- **FR-001** `[script.NAME]` with `exec`; `"script:NAME"` in `panel.items` shows it.
- **FR-002** `interval` runs it that long after each run ended; without one it is kept running
  and each line is an update.
- **FR-003** Output is plain text (text, tooltip, class) or one JSON object: `text`, `tooltip`,
  `class`, `percentage` as waybar's, plus `icon`. Markup and control characters are removed.
- **FR-004** Bounds: 16 KiB per run or line, 256 characters of text, a longer line is skipped.
- **FR-005** At most ten reads a second of one script; the loop never blocks.
- **FR-006** A run past `timeout` is killed. A failure shows the last text dimmed, or `!`, and
  says why in the tooltip. A kept script that ends is restarted after 1 s, doubling to 60 s.
- **FR-007** Each command has a process group; it is killed with the item, a changed table, the
  end of a run, and the end of the bar, also by SIGKILL.
- **FR-008** A script runs once, and only while a bar shows its item.
- **FR-009** Vertical bar: picture above text, wrapped at spaces into `max_lines`, cut with `…`.
  Horizontal: one line, cut after `max_length` characters.
- **FR-010** After a click that runs a command, a script with an interval runs again.

## Success Criteria

- **SC-001** With a script printing without pause the bar changes at most ten times a second.
- **SC-002** After reload, removal, exit and SIGKILL no process of a script is left.

## Assumptions

- Waybar's `return-type`, `format`, `format-icons`, `exec-if`, `restart-interval` and `signal`
  are not provided: a shell script can do the first four.
- A script's standard error goes to the bar's, unbounded.
- A program that leaves its process group (`setsid`) is not followed.
- Outputs that are only switched off do not stop scripts: the protocols do not say so.
