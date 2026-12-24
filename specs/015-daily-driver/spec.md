# Feature Specification: Daily driver (M8, preparable part)

**Created**: 2026-12-24 | **Input**: roadmap M8, all of it that needs no live session

## User stories

1. **A stranger (P1)** runs specbar without a configuration and gets a usable bar: no launcher
   entries of somebody else, no special fonts, no empty boxes. A battery and a volume are
   recognisable without an icon font.
2. **The maintainer (P1)** copies one example file and gets the bar as `tint2rc` has it, plus what
   waybar adds: volume, a `fuzzel` start button, a screenshot button and the German calendar.
3. **A tint2 user (P2)** can read which visible differences remain, with numbers.
4. **Anyone who leaves it running (P1)**: it survives the compositor reconfiguring, outputs coming
   and going, peers restarting and hours of use, without growing.
5. **A new user (P2)** can follow the documents from a clean clone, switch from another bar and
   switch back.

## Requirements

- **FR-001** The defaults name no file from a home directory and no launcher entry; an empty
  launcher takes no room.
- **FR-002** The default fonts are generic families (`monospace`, `sans-serif`, `serif`), which
  resolve to an installed font on any system that has one.
- **FR-003** A battery or volume glyph that no installed font has is replaced by a symbol the bar
  draws itself, in the module's colour, telling level, charging, mains, mute and bluetooth apart.
- **FR-004** `examples/config.toml` equals the defaults. Structure and colours stay tint2's.
- **FR-005** `examples/tint2.toml`: the modules of `LTSBC` plus volume between battery and clock,
  a start button (`fuzzel`) before the launcher entries, a screenshot button
  and calendar settings. No absolute home path.
- **FR-006** With that file the modules shared with the old defaults look pixel for pixel as before.
- **FR-007** Visible differences from tint2 are measured; specbar faults are fixed; the rest is
  listed in `docs/from-tint2.md`.
- **FR-008** `labwc --reconfigure` (also with other workspaces), hotplug with popups open, mode and
  scale changes, and IPC, session bus, UPower and sound server leaving and returning cause no
  crash, no stale display and no growth of memory, descriptors or child processes.
- **FR-009** Idle wakeups (3 minutes or more), CPU time, RSS and PSS of a release build are
  recorded with the method, and beside them those of waybar and tint2 where practical.
- **FR-010** `docs/switching.md` gives the steps to try specbar beside the running bar, to switch,
  to check and to go back, and claims nothing untested.

## Success criteria

- Defaults on a system without Nerd Fonts show every module legibly.
- Zero differing pixels in the FR-006 comparison.
- After the soak, open descriptors and children equal those at the start and memory is level.
- A clean clone builds, tests and starts by the README's words alone.

## Assumptions

- Generic defaults change the default date in the calendar's clipboard to `yyyy-MM-dd`.
- The clock stays in English in that example, as with the old defaults (`tint2` in an
  `en_US` session shows English too).
- Live steps (installing labwc, autostart, suspend, a week of use) are the maintainer's.
