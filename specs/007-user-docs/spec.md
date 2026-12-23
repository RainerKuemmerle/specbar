# Feature Specification: README, screenshots and user documentation

**Feature directory**: `007-user-docs` (on `main`) | **Created**: 2026-12-23 | **Status**: Implemented

**Input**: roadmap M5.5.

## User Scenarios & Testing

### US1: Decide whether to try it (P1)

A visitor of the project page sees what specbar looks like, what it does, what is missing and how
it was made, and can tell whether it fits their compositor.

### US2: Set it up and change it (P1)

A user builds and starts the bar from the README, changes it with the configuration guide, moves
over from tint2 with a table, and finds the cause of a problem from the message the bar printed.

### US3: Keep it true (P2)

Whoever changes something visible or configurable can remake the screenshots with one command,
and the tests tell them when the guide lags behind.

## Requirements

- **FR-001**: One script MUST make all screenshots in the headless rig, from a fixed
  configuration, with its own example windows, icons and background.
- **FR-002**: Screenshots MUST show no name, path, application or setting of the person who runs
  the script, and nothing of unclear licence.
- **FR-003**: Images: the whole bar on a desktop with windows on several workspaces; close-ups of
  the workspace boxes (active, minimized, sticky), of a hovered launcher and of a tooltip. Output
  scale 2, each below 150 kB.
- **FR-004**: `README.md`: description, screenshot, features, status, requirements, build and
  install, autostart, minimal configuration, links, how it is made, licence. Every statement true.
- **FR-005**: `docs/configuration.md` MUST give every key with type, default, example and meaning,
  and explain colours, backgrounds, pointer states, fonts, icons, mouse actions and the file.
- **FR-006**: `docs/from-tint2.md` MUST map each tint2 setting of the reference setup to a key, a
  deliberate difference or nothing, and list behaviour differences.
- **FR-007**: `docs/troubleshooting.md` MUST cover missing icons and fonts, missing workspace
  boxes and each message the bar prints.
- **FR-008**: `cargo test` MUST fail for a config key missing from the guide, a documented default
  or example that is wrong or does not parse, and a broken relative link or image.
- **FR-009**: `CLAUDE.md` MUST carry the rule that visible or configurable changes update README,
  guides and screenshots, and say how to run the script.

## Success Criteria

- **SC-001**: Two runs of the script give identical images, except where the time of day shows.
- **SC-002**: A clean clone builds and runs by the README's instructions.
- **SC-003**: Every default in the guide is verified against the program by a test.

## Assumptions

- The clock shows the real time in screenshots: no tool to fake it is installed, and the product
  gets no test hook for this.
- Screenshots need the labwc build with the IPC, given in `LABWC_BIN`.
- The example icons are drawn by the script, so no third party's logo appears.
- The fork is public at `github.com/RainerKuemmerle/labwc`, branch `rainer/ipc` (checked without
  credentials). specbar has no public URL yet; the README marks the place.
- A comparison image with tint2 is left to M8.
