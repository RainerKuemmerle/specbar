# Tasks: Tray icons and actions

[spec](spec.md), [plan](plan.md), [data model](data-model.md). Tests ship with their code.

## Foundation

- [ ] T001 Move zbus to dependencies in `Cargo.toml`
- [ ] T002 Items, sorting, tooltip text and markup removal in `src/tray/mod.rs` (data-model.md
  Item.title, Item.tooltip), with tests
- [ ] T003 Typed, bounded property reading in `src/tray/props.rs` (data-model.md Item.pixmap,
  Item.icon name, Item.theme path), with tests for wrong types and sizes

## US1: see the tray

- [ ] T004 [US1] Watcher interface and registration strings in `src/tray/watcher.rs`
  (data-model.md Item.bus name, object path, items)
- [ ] T005 [US1] Host in `src/tray/host.rs`: address, names, both roles and takeover, items,
  signals, delayed re-reads, reconnect backoff
- [ ] T006 [US1] `tests/tray.rs` with a private bus: registration forms, updates, hang, crash,
  bogus data, too many items, both roles, takeover, bus loss
- [ ] T007 [US1] `examples/tray_item.rs`
- [ ] T008 [P] [US1] IconThemePath search in `src/tray/themed.rs`, with tests (data-model.md
  directory search, file)
- [ ] T009 [P] [US1] "tray" and `[tray]` in `src/config.rs`, `examples/config.toml`
- [ ] T010 [US1] Panel item in `src/layout.rs`, image from pixels in `src/scene.rs`,
  `src/paint.rs`, `src/icons/mod.rs`, with tests
- [ ] T011 [US1] Glue in `src/wayland/app/tray.rs` and `src/wayland/app.rs`, `src/lib.rs`

## US2: act on an icon

- [ ] T012 [US2] Activate, secondary, scroll, context menu and the fallback in `src/tray/host.rs`,
  with tests in `tests/tray.rs`
- [ ] T013 [US2] Clicks, wheel and activation token in `src/wayland/app.rs`,
  `src/wayland/activation.rs`

## US3: tooltip

- [ ] T014 [US3] Tooltip text in `src/wayland/app/tooltips.rs`

## Finish

- [ ] T015 Rig checks at scales 1 and 1.5 on two outputs; RSS and wakeups; results in
  `quickstart.md`
- [ ] T016 README, `docs/`, screenshots through `scripts/screenshots.sh`, `CLAUDE.md`
