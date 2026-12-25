# Tasks: Battery details

## US1/US2: the drawn battery

- [X] T001 [US2] One drawn battery for all states, with level, signs and gap, and its unit tests
  in `src/symbols.rs`
- [X] T002 [US1] `icons = []`, optional charging and plugged glyphs, `sign_color`, with config
  tests in `src/config.rs`; `examples/config.toml`
- [X] T003 [US1] Choose glyph or drawing in `src/wayland/app/battery.rs` and `app.rs`; test the
  choice there

## US3: several batteries

- [X] T004 [US3] `Snapshot::tooltip()` with a line per battery and its tests in
  `src/battery/mod.rs`
- [X] T005 [US3] Keep and show it in `src/wayland/app/battery.rs`
- [X] T006 [US3] `tests/battery.rs`: made-up batteries one, two, mixed, unknown capacity, one
  unplugged and one appearing while running, stable order, a mouse; and `icons = []` with a
  reload in a running bar

## Polish

- [ ] T007 Rig pictures (quickstart.md), results recorded there
- [ ] T008 README, `docs/configuration.md`, `docs/troubleshooting.md` if it applies, screenshot
  through `scripts/screenshots.sh`, `CLAUDE.md`
- [ ] T009 fmt, clippy, test rounds
