# Tasks: translations for scripts of one's own

- [ ] T001 `src/i18n.rs`: candidate languages; a script's file read without an original;
      `for_script`; unit tests of choice, precedence, plurals, unchanged without (FR-002–006)
- [ ] T002 `src/script/translations.rs`: reading a directory, bounds, problems; unit tests with
      missing, broken and odd files (FR-007, FR-008)
- [ ] T003 `src/config.rs`: the key, `~/`; test (FR-001)
- [ ] T004 `src/wayland/app/script_words.rs`, `src/watch.rs`: load, watch, report once; wired into
      start, reload and `sync_scripts` (FR-008, FR-009)
- [ ] T005 `tests/language.rs`: running bar: words, restart on a file or `language` change, one
      message, unchanged without the key
- [ ] T006 `examples/scripts/backup.sh` and its `de.toml`, `debian/specbar.examples`; tests in
      `tests/example_scripts.rs` and `tests/translations.rs`
- [ ] T007 Docs: guide in `docs/translating.md` (its example run by a test), `configuration.md`,
      `troubleshooting.md`, `README.md`, `examples/config.toml`, `CLAUDE.md` layout
- [ ] T008 Rig: pictures in German and English, change of a file while running; `quickstart.md`
- [ ] T009 Checks, test suite five times
