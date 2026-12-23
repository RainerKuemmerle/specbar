# Implementation Plan: README, screenshots and user documentation

**Branch**: on `main` | **Spec**: [spec.md](spec.md)

## Summary

A shell script drives the headless rig for the images. The documentation is Markdown. One
integration test reads it and checks it against the program.

## Technical Context

**New dependencies**: none (`toml` is already a dependency). The script needs, beyond the rig's
tools, `magick` and `swaybg`, which are no dependencies of specbar.

## Design

- **Screenshots** (`scripts/screenshots.sh`): a temporary `HOME` and XDG directories; desktop
  entries and SVG icons written by the script; a gradient made by `magick` behind the windows; four
  workspaces from its own `rc.xml`; one output at 1600x1000, scale 2 (800x500 logical).
  `examples/toplevels` gets optional `TOPLEVELS_SIZE` and `TOPLEVELS_LOOK` so that the windows
  look like windows; without them it behaves as before. Fonts are ones that are installed
  system-wide (Ubuntu Mono, Liberation Sans), as a temporary `HOME` hides the user's.
- **Keys without a second list**: the config structs reject unknown keys and name the known ones
  in the error. `tests/docs.rs` asks for them that way, table by table, and requires a row per key
  in `docs/configuration.md`. A row's default and example are TOML; the default must give the
  default configuration.
- Every `toml` code block in the README and guides must parse. Relative links and images must
  exist.
- Behaviour claims are taken from the source and the earlier specs' recorded checks.

## Constitution Check

- **I, II**: no change to the running bar.
- **III**: the README says which part needs the labwc fork.
- **IV**: the documentation test is part of the change.

No deviations.
