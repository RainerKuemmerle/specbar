# Feature Specification: Built-in themes as files

**Feature**: `034-themes-as-files` | **Created**: 2026-12-26 | **Status**: Accepted
**Input**: Roadmap M21: the built-in themes are files, as the translations are.

## User Scenarios & Testing

### User Story 1 - A new theme needs no Rust (P1)

Who adds a theme to specbar writes `themes/NAME.toml`, in the format of a theme file of one's own,
and builds.

1. **Given** such a file, **then** `theme = "NAME"` works, the error for an unknown theme lists it
   and the tests on roles and readable text cover it.
2. **Given** a file whose `base` is unknown or goes in a circle, **then** the tests fail.

### User Story 2 - A built-in theme as a start (P1)

A user copies a built-in theme's file beside the configuration and changes it.

1. **Given** a copy of any built-in file under another name, **then** it looks as the original.
2. **Given** `light = true` in a theme file of one's own, **then** hovered and pressed icons
   darken, as in Latte.

### User Story 3 - Nothing looks different (P1)

**Given** any of the five themes, **then** every colour and whether it is light are as before.

## Requirements

- **FR-001**: One file in `themes/` per built-in theme, part of the program. Nothing is read from
  `/usr/share` while running.
- **FR-002**: Keys: `base`, `light`, `accent`, `[palette]`. What a file does not say comes from
  `base`, or without it from `default`; `default.toml` starts from nothing.
- **FR-003**: `light = true|false`, for every theme file; inherited when absent.
- **FR-004**: A built-in file may name a built-in base, which may have one; a user's file can name
  only a built-in theme.
- **FR-005**: `default` is first in lists and messages, the others follow by name.
- **FR-006**: The Catppuccin flavours state their roles once, in Mocha.
- **FR-007**: The package installs the files as examples.

## Success Criteria

- **SC-001**: A test compares all colours of the five themes with those taken before the change.
- **SC-002**: Start-up does not get measurably slower.
