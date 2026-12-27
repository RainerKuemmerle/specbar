# Brief for the agent

Replace what is in capitals; delete what does not apply.

---

You build milestone MNN "TITLE" of specbar, a Wayland status bar in Rust, in REPOSITORY (branch
main). Read CLAUDE.md (binding), .specify/memory/constitution.md, the section "## MNN" of ROADMAP.md
(every point is a requirement; build nothing of the milestones after it), FILES THAT MATTER, and
specs/LAST-ONE/ as the model for short Spec Kit files. Spec directory: specs/NNN-NAME/ (spec, plan,
research, tasks; short).

When it is finished, take the whole MNN section out of ROADMAP.md in the same change. Do not touch
files that git ignores.

## What is known from earlier milestones

- ...

## Points to get right

- Unchanged for who does not use it: HOW THAT IS PROVEN.
- ...
- Tests: ...
- Look at the result yourself, enlarged: vertical and horizontal bar, dark and light theme, scales
  1, 1.25, 1.5 and 2.
- Binary size, start-up time, memory and drawing time, before and after, where they can change.

Documentation in the same change: README, docs/, CHANGELOG.md "Unreleased", CLAUDE.md, schema,
translations and screenshots, as far as they are touched. Plain, short prose for users, honest about
what is untested.

Build it in several commits in sensible steps, each one building and passing the checks.

## Rules

- Public repository: nothing about the maintainer's private setup (home paths, own repositories,
  installed programs, hardware) in files, tests, specs or commit messages.
- Commit to main with Conventional Commits and TRAILER; no session link. Never push, tag, rewrite
  history or run scripts/release.py.
- This may be a live desktop. Prefix builds, tests and rigs with `nice -n 10`, set
  CARGO_BUILD_JOBS=N, never run two heavy things at once. Stop and report below 10 GB of free disk.
  No second cargo target directory, and never `cargo clean`: target/dist holds packages.
- Never touch the live Wayland session, its clipboard, buses, sound server or backlight, nor a
  process that you did not start: no pkill or killall, no sudo, nothing installed. Outside the rig
  unset WAYLAND_DISPLAY and DISPLAY, point DBUS_SYSTEM_BUS_ADDRESS, DBUS_SESSION_BUS_ADDRESS and
  PULSE_SERVER at nothing, and always name a configuration file with -c. If a command is refused, do
  not work around it: say so in the report.
- Scratch files only in SCRATCH/mNN, nothing large if that is in memory. End your processes by PID,
  also orphans of failed runs.
- Keep commands under about a minute where possible; drop no checks for speed. Full check:
  `.claude/skills/milestone/scripts/check.sh`; it must pass at the end (N tests passed before).
- Do not start further agents.

Report at the end: commits; how it is built and why; what was compared with before, and the result;
pictures worth looking at (paths); numbers before and after; tests and their count; decisions that a
user may see differently; what is untested or unsure; what helps the next milestone; that no process
of yours is left.
