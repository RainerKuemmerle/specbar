# Feature Specification: Split the configuration code

**Feature**: `040-split-config` | **Created**: 2026-12-26 | **Status**: Implemented
**Input**: Roadmap M27. A refactoring; nothing changes for users.

## User Scenarios & Testing

### US1 — Nothing changes (P1)

**Given** any configuration file, **when** specbar reads it, **then** the settings, the exit status
and the messages, with their line numbers, are what they were; of several mistakes the same one is
named.

### US2 — Find the code (P2)

A developer who changes one table of the file finds its type, its default, its form in the file
and its checks, each in a file of bounded size.

## Requirements

- **FR-001**: `src/config.rs` becomes `src/config/`: types, defaults, tables as written, and
  reading and checking, in files of their own with their tests.
- **FR-002**: The function that builds the configuration has one part per table.
- **FR-003**: Each default is written in one place.
- **FR-004**: The paths `config::...` used by the rest of the code and the tests stay.
- **FR-005**: No new dependency; no behaviour, message or documentation for users changes.

## Success Criteria

- **SC-001**: Old and new binary give the same status and output for a corpus of good and bad
  files, and the same parsed configuration for the good ones.
- **SC-002**: The bar looks the same apart from the clock.
- **SC-003**: Size, start-up time and memory are not worse beyond noise.
- **SC-004**: The tests pass, none changed but for where they are.
