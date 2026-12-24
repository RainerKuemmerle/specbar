# Tasks: Comfort

## Phase 1: Watching and reloading (US1, the MVP)
- [ ] T001 [US1] `src/watch.rs`: path walk to inotify watches, self events, settling; unit tests (in place, rename, delete and recreate, missing directory, swapped links and linked directories, quiet otherwise)
- [ ] T002 [US1] `src/lib.rs`, `src/main.rs`: load again from the same path; broken file keeps the old settings, reported once
- [ ] T003 [US1] `src/wayland/app/reload.rs`: apply a configuration (caches, popups, pointer, services, protocols, bars); `toplevels.rs`, `workspaces.rs`, `bar.rs`, `app.rs`
- [ ] T004 [US1] `tests/reload.rs`: binary against the fake compositor: change, no change, broken and fixed, module added and removed, edge and size, hundreds of reloads

## Phase 2: Per monitor (US2)
- [ ] T005 [US2] `src/config.rs`: `[[monitor]]`, matching, errors; unit tests
- [ ] T006 [US2] `src/wayland/app.rs`, `bar.rs`, `layout.rs`, `app/*.rs`: a panel per bar, output name and description, clock step over the shown edges
- [ ] T007 [US2] `tests/monitors.rs`: two outputs with different sections and none, hotplug, reload

## Phase 3: Restart (US3)
- [ ] T008 [US3] `src/supervise.rs`, `src/main.rs`, `Cargo.toml`: supervisor and policy; unit tests
- [ ] T009 [US3] `tests/restart.rs`: killed bar returns, launched programs survive, gives up, no restart for config and usage errors, signals, lost compositor; `tests/idle.rs` counts both processes

## Phase 4: Package (US4)
- [ ] T010 [P] [US4] `debian/` (control, rules, changelog, copyright, manual page, licence collection), `.gitignore`
- [ ] T011 [US4] Build in the scratch directory, list, run from the extracted tree in the rig, lintian

## Phase 5: Proof and documents
- [ ] T012 Rig: reload, per monitor, hotplug, crash with a real labwc; pixel and wakeup comparison with the old build; memory
- [ ] T013 README, `docs/`, `examples/`, `CLAUDE.md`, `quickstart.md`
