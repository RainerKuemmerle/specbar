# specbar Constitution

specbar is a simple status bar for Wayland, in the spirit of tint2 on X11. It is also an experiment
in fully agentic development: agents write the specs, code and tests under human direction.

## Core Principles

### I. Lean and Event-Driven

- State that a protocol, socket or file descriptor can announce MUST be consumed as events.
  Polling is allowed only where no event source exists, and the plan MUST name each case.
- Timers MUST NOT fire more often than the displayed value can change.
- The bar MUST redraw only when visible content changes.
- Each new direct dependency MUST be justified in the plan, including why the standard library or
  an existing dependency does not suffice.

Rationale: a bar runs for the whole session, so idle wakeups and memory are a permanent cost.

### II. Robust IPC

- Everything received over IPC MUST be treated as untrusted: validated, bounded in size, and
  rejected without a panic when malformed.
- Unknown fields and events MUST be ignored, so that newer peers do not break older bars.
- Loss of an auxiliary IPC connection MUST NOT terminate the bar. It MUST show a degraded state
  and reconnect with bounded backoff. If the Wayland connection itself is lost, the bar MUST exit
  cleanly with a diagnostic.
- Any protocol that specbar defines MUST be documented and versioned. Breaking changes MUST
  increase the protocol version.

Rationale: the compositor and the bar are released and restarted independently.

### III. Upstream-Friendly

- Standard Wayland protocols, then widely implemented extensions such as the wlr protocols, MUST be
  preferred over compositor-specific IPC. Using the latter requires a documented gap in the former.
- Compositor-specific features MUST be optional at runtime. The bar MUST still start on a
  compositor that lacks them, provided it supports the protocols needed to display a bar.
- specbar MUST NOT require private patches to a compositor for its core features.
- Contributions to other projects MUST follow their style, licence and contribution rules.
  In particular, labwc does not accept AI-generated content in code, issues, discussions or PR
  descriptions, so agent output MUST NOT be submitted there.

Rationale: standards keep the bar portable, and upstream maintainers set the terms for their code.

### IV. Tests Ship With the Change

- Changes to logic, parsing, configuration or IPC MUST include automated tests in the same change.
- Bug fixes MUST include a regression test that fails without the fix. If the bug can only be
  observed visually, the manual check MUST be recorded instead.
- IPC tests MUST cover malformed input and disconnects, as well as valid messages.
- Rendering and interaction MAY be verified manually, with the steps and result recorded.
- Tests MUST NOT be deleted, skipped or weakened merely to make a change pass.

Rationale: when agents write the code, tests are the main evidence that it works.

## Technology and Scope Constraints

- specbar MUST be written in stable Rust and built with Cargo. `Cargo.lock` MUST be committed.
- `unsafe` code MUST be confined to small modules, with a `SAFETY` comment on every block.
- The target is Wayland only. X11 support is out of scope.
- labwc is the reference compositor for manual verification.
- TODO(LICENSE): choose the project licence. Until then, code MUST NOT be copied from other projects.
  Afterwards, copied code and dependencies MUST be compatible with the chosen licence.

## Agentic Development Workflow

- Each feature MUST follow the Spec Kit order: specify, plan, tasks, implement. Trivial fixes that
  do not change specified behaviour MAY skip it.
- Every plan MUST include a check against the principles above, and MUST justify any deviation.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` MUST pass before a
  change is considered complete.
- Agents MUST report failed checks, skipped steps and unverified behaviour explicitly.
- Agents MUST ask the human maintainer when a requirement is ambiguous and the choice changes
  user-visible behaviour.

## Governance

- This constitution takes precedence over other project practices, specs and plans.
- Amendments: anyone, including an agent, MAY propose a change. The human maintainer MUST approve
  it before it takes effect. The amendment MUST state its reason and its effect on existing work.
- Versioning: MAJOR for removing or redefining a principle incompatibly, MINOR for adding a
  principle or section or materially expanding one, PATCH for clarifications.
- Compliance: every plan and every change review MUST check compliance. A violation MUST be fixed,
  justified in the plan, or resolved by amending this document first.

**Version**: 1.0.0 | **Ratified**: 2026-12-23 | **Last Amended**: 2026-12-23
