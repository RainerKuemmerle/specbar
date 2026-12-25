# Tasks: translations for scripts of one's own

- [X] T001 `src/i18n.rs`: candidate languages; a script's file; `for_script`; bar's script words
      gone; unit tests of choice and plurals (FR-003–007)
- [X] T002 `src/script/translations.rs`: script file of a command, folder, reading, problems; unit
      tests with odd commands, links, missing, broken and odd files (FR-001, FR-002, FR-007, FR-008)
- [X] T003 `src/config.rs`: the key; `script_words.rs`, `src/watch.rs`: load, watch, report once;
      wired into start, reload and `sync_scripts` (FR-008, FR-009)
- [X] T004 Move the words to `examples/scripts/translations/`; `tests/translations.rs`,
      `scripts/translations.py`, `tests/common/words.rs` and the script tests follow (FR-010)
- [X] T005 `tests/language.rs`: running bar: folder found, restart on changes, one message,
      nothing without a folder
- [X] T006 `debian/specbar.examples`, `debian/rules` (FR-010); not built, see quickstart.md
- [X] T007 Docs: guide in `docs/translating.md` (its example run by a test), `configuration.md`,
      `troubleshooting.md`, `README.md`, `examples/config.toml`, `CLAUDE.md` layout (FR-011)
- [X] T008 Rig: pictures in German and English, change of a file while running; `quickstart.md`
- [ ] T009 Checks, test suite five times
