# Feature Specification: Translations for scripts of one's own

**Feature**: `033-script-translations` | **Created**: 2026-12-25 | **Status**: Accepted
**Input**: Roadmap M20

## User Scenarios & Testing

### User Story 1 - A script of one's own speaks the bar's language (P1)

The author of a script puts `de.toml`, `fr.toml`, ... in a directory, names it in the script's
table, and the script gets the words of the bar's language as the example scripts get theirs.

```toml
[script.backup]
exec = "~/bin/backup.sh"
translations = "~/bin/backup-translations"
```

**Independent test**: run the bar in German with such a script and see it say German words.

1. **Given** a `de.toml` with `last_run`, **when** the bar speaks German, **then** the script has
   `SPECBAR_TR_last_run`, `SPECBAR_LANG=de`, `SPECBAR_PLURAL` and `SPECBAR_DAYS`.
2. **Given** the same script run by hand, or in an English session, **then** it speaks its own
   English.
3. **Given** a `cs.toml` (a language specbar lacks) and a Czech session, **then** the script is told
   Czech while the bar stays English.

### User Story 2 - Changes and mistakes (P2)

The author edits a file and sees it at once; a mistake is named once and nothing else breaks.

1. **Given** a running bar, **when** a translation file or `language` changes, **then** the script
   starts again with the new words.
2. **Given** a broken file or a missing directory, **then** one message on standard error, the
   script runs in English, the bar goes on.

### User Story 3 - An author learns how (P2)

A guide with a complete example, and a shipped example script with its German file.

## Requirements

- **FR-001**: `translations = "DIR"` in `[script.NAME]`; `""` or no key is none. A leading `~/` (or
  `~` alone) is the home directory; a relative path starts at the configuration file's directory.
- **FR-002**: The file is `DIR/CODE.toml`, `CODE` the two or three letters of a language, in the
  format of specbar's `translations/*.toml`: `[language]` with `plural` and `locale`, `[text]` with
  texts and tables of plural forms.
- **FR-003**: The language of a script is chosen as the bar's is, among the languages that specbar
  has **or** the script has a usable file for: `language` of the configuration, else `LANGUAGE`,
  then `LC_ALL` / `LC_MESSAGES` / `LANG`. English is never read from a file.
- **FR-004**: A name `N` of `[text]` becomes `SPECBAR_TR_N` (counted: `SPECBAR_TR_N_FORM`), without
  `script_`. It replaces specbar's own of the same name, in every form.
- **FR-005**: `SPECBAR_LANG`, `SPECBAR_PLURAL`, `SPECBAR_DAYS` describe the language of the words
  the script is given (contract). Only for this script; the bar itself is unchanged.
- **FR-006**: Without the key, the environment is exactly as before.
- **FR-007**: Bounds: file 64 KiB; 256 entries; a name of 1 to 64 of `A-Z a-z 0-9 _`; a text of
  1024 bytes without control characters (so no NUL); all names and texts of one script 32 KiB.
  What is over or wrong is left out, the rest is used.
- **FR-008**: Reported on standard error, once while it stays so: a directory that is missing or
  none; a file that is there and cannot be read or is not TOML with a `[text]` table; entries and
  headers left out (the first, and how many more). Not reported: no file for the language.
- **FR-009**: A change of a file that may be read, or of the configuration, takes effect in the
  running bar; a script whose words changed starts again. Nothing polls; odd files (FIFO, device,
  huge) never block.
- **FR-010**: An example script with a translations directory (German), installed with the other
  examples; a guide for authors; configuration and troubleshooting docs.

## Success Criteria

- **SC-001**: A script is translated by adding one directory and one key, with no change to specbar.
- **SC-002**: No configuration without the key behaves differently.
- **SC-003**: No content of a translations directory stops or stalls the bar.

## Assumptions

- Only `CODE.toml`, no `pt_BR.toml`: as specbar's own files.
- There is no English original to compare against, so placeholders are not checked; the script
  fills them.
- The words go to the script's `exec` only, as now, not to its click commands.
- A language of its own for a script changes nothing on the bar, also not the clock.
