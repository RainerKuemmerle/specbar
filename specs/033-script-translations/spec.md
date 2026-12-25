# Feature Specification: Translations for scripts of one's own

**Feature**: `033-script-translations` | **Created**: 2026-12-25 | **Status**: Accepted
**Input**: Roadmap M20, amended by the maintainer the same day: the texts are found next to the
script without configuration, and the example scripts use the same way.

## User Scenarios & Testing

### User Story 1 - A script of one's own speaks the bar's language (P1)

The author of a script puts a folder `translations/` with `de.toml`, `fr.toml`, ... beside it,
and the script gets the words of the bar's language.

```toml
[script.backup]
exec = "~/bin/backup/backup.sh"     # reads ~/bin/backup/translations/de.toml
```

**Independent test**: run the bar in German with such a script and see it say German words.

1. **Given** a `de.toml` with `last_run`, **when** the bar speaks German, **then** the script has
   `SPECBAR_TR_last_run`, `SPECBAR_LANG=de`, `SPECBAR_PLURAL` and `SPECBAR_DAYS`.
2. **Given** the same script run by hand, or in an English session, **then** it speaks its own
   English.
3. **Given** a `cs.toml` (a language specbar lacks) and a Czech session, **then** the script is told
   Czech while the bar stays English.
4. **Given** a command in which no script file can be seen, **then** `translations = "DIR"` names
   the folder.

### User Story 2 - The example scripts work the same way (P1)

Their words live in `examples/scripts/translations/`, in all of the bar's languages; the bar has
none of them.

1. **Given** the examples used from their folder (or the package's), **then** they speak what they
   spoke before.
2. **Given** a script copied without the folder, **then** it speaks English.

### User Story 3 - Changes and mistakes (P2)

1. **Given** a running bar, **when** a translation file or `language` changes, **then** the script
   starts again with the new words.
2. **Given** a broken file, **then** one message on standard error, the script runs in English for
   what is broken, the bar goes on.

### User Story 4 - An author learns how (P2)

A guide with a complete example.

## Requirements

- **FR-001 (the script file)**: From `exec`, without running anything: `NAME=value` words are
  skipped (also `env`), and a plain interpreter (`sh bash dash zsh ksh fish python python3 perl
  ruby lua node`, by name or full path). The next word is the script if it is a path starting with
  `/` or an unquoted `~/`. Quotes and backslashes are read as the shell does. There is none if: a
  `| & ; < > ( )` or newline stands outside quotes anywhere in the command; the word holds a
  variable, a command substitution or a pattern (`* ? [`); it is a bare or relative name; or the
  interpreter is followed by an option.
- **FR-002 (the folder)**: `translations = "DIR"` if given (a leading `~` is the home directory, a
  relative path starts at the configuration file's directory). Else `translations/` in the
  directory of the script as named, and if that is no directory and the script is a symbolic
  link, in the directory of the file it leads to.
- **FR-003**: The file is `DIR/CODE.toml`, `CODE` the two or three letters of a language, in the
  format of specbar's `translations/*.toml`: `[language]` with `plural` and `locale`, `[text]`
  with texts and tables of plural forms.
- **FR-004**: The language of a script is chosen as the bar's is, among the languages that specbar
  has **or** the folder has a usable file for: `language` of the configuration, else `LANGUAGE`,
  then `LC_ALL` / `LC_MESSAGES` / `LANG`. English is never read from a file.
- **FR-005**: A name `N` of `[text]` becomes `SPECBAR_TR_N` (counted: `SPECBAR_TR_N_FORM`). These
  are the only words a script is told: the bar has none for scripts.
- **FR-006**: `SPECBAR_LANG`, `SPECBAR_PLURAL`, `SPECBAR_DAYS` describe the language of the words
  the script is given (contract). Without a folder they are what every script is told, as before.
- **FR-007**: Bounds: file 64 KiB; 256 entries; a name of 1 to 64 of `A-Z a-z 0-9 _`; a text of
  1024 bytes without control characters (so no NUL); all names and texts of one folder's file
  32 KiB. What is over or wrong is left out, the rest is used.
- **FR-008**: Reported on standard error, once while it stays so: a `translations` directory that
  is missing or none; a file that is there and cannot be read or is not TOML with a `[text]`
  table; entries and headers left out (the first, and how many more). Not reported: no folder at
  the default place, no file for the language, a command with no script in it.
- **FR-009**: A change of a file that may be read, of the folder's presence, of the script link or
  of the configuration takes effect in the running bar; a script whose words changed starts
  again. Nothing polls; odd files (FIFO, device, huge) never block.
- **FR-010**: The words of the seven example scripts are in `examples/scripts/translations/`, in
  every language of the bar, with `en.toml` as the original that says where each appears; checked
  as strictly as the bar's own. The names the scripts read stay. The Debian package installs the
  folder beside the scripts, uncompressed.
- **FR-011**: Docs: guide, rule of FR-001 and FR-002, and that a copied script needs its folder.

## Success Criteria

- **SC-001**: A script is translated by adding a folder beside it, with no configuration.
- **SC-002**: The example scripts say in every language what they said before.
- **SC-003**: No content of a command or folder stops or stalls the bar.

## Assumptions

- Only `CODE.toml`, no `pt_BR.toml`: as specbar's own files.
- A script's file has no original to compare against, so placeholders are not checked at run time.
- The words go to the script's `exec` only, not to its click commands.
- A language of its own for a script changes nothing on the bar, also not the clock.
- **Upgrade**: a copy of an example script made before this has no folder beside it and speaks
  English until the folder is copied too. A script of one's own that read the bar's words for the
  examples (`SPECBAR_TR_decimal`, ...) no longer gets them.
