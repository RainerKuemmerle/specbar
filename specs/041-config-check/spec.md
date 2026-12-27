# Feature Specification: Better checking of the configuration

**Feature**: `041-config-check` | **Created**: 2026-12-27 | **Status**: Implemented
**Input**: Roadmap M28.

## User Scenarios & Testing

### US1 — Find every mistake at once (P1)

1. **Given** a file with several mistakes, **when** specbar reads it, **then** all of them are told
   in the order of their lines, each with file, line and column, the key, the line with a mark under
   the wrong part, and what is expected or meant.
2. After a syntax error only that one is told.
3. A wrong value causes one message: nothing else is reported because of it.

### US2 — Check without a bar (P1)

`specbar --check [-c FILE]` needs no compositor and no bus, starts nothing and writes nothing. Its
statuses are in [contracts/output.md](contracts/output.md). It also warns of what has no effect.

### US3 — See it on the bar (P1)

A running bar that reads a bad file keeps its settings and shows a sign with the first mistake as
its tooltip, on every bar. It goes once the file is right.

### US4 — Help while typing (P2)

A JSON schema of the file lets an editor complete keys and mark mistakes.

### Edge Cases

- A file that is missing, a directory, not UTF-8 or larger than the bound is one mistake.
- Tabs, wide and combining characters, CRLF and very long lines keep the mark under the wrong part.
- Control characters of the file never reach the terminal.
- A `[[monitor]]` of another size reads the whole file again: a mistake is told once.

## Requirements

- **FR1** A file without mistakes gives exactly the configuration that it gave before; a file is
  refused exactly when it was before.
- **FR2** At most 20 mistakes and 20 warnings are printed; how many more there are is said.
- **FR3** Warnings stop nothing. A setting that equals its default causes none. The examples, the
  themes and the guides give none, apart from what depends on what is installed.
- **FR4** The start of the bar does not look up fonts or icon themes for warnings.
- **FR5** Colours only on a terminal, not with a non-empty `NO_COLOR` or `TERM=dumb`.
- **FR6** A right file leaves the bar pixel for pixel as before.
- **FR7** The schema fails a test when it and the code disagree on a key, a kind or a bound.

## Success Criteria

- A table of mistakes has its exact output in `tests/data/mistakes/`.
- Broken files of many kinds end without a panic or a hang and with bounded output.
