# Implementation Plan: Split the configuration code

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-26

## Summary

A move in steps, each building and passing the checks: the file becomes a directory, then the
tables as written, the types, the defaults and the reading leave it; the long function is cut
into one method per table; last, defaults that are written twice become one.

## Constitution Check

Lean: no dependency, no work at run time added. Tests: the existing ones move with their code.
No deviation.

## Design

See [research.md](research.md) for the cuts.

- `src/config/mod.rs`: declarations and the public names.
- `src/config/types.rs`: what the bar uses.
- `src/config/defaults.rs`: every default.
- `src/config/tables.rs`, `values.rs`: the file as written (serde).
- `src/config/read/`: reading and checking, a method of `Reader` per table.
