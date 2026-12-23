# Feature Specification: Project Skeleton

**Feature Branch**: `001-project-skeleton` (work happens on `main`)

**Created**: 2026-12-23

**Status**: Implemented

**Input**: Roadmap milestone M0: a runnable specbar that connects to the compositor, idles in one
event loop without polling, stops cleanly, and reports a missing or lost compositor connection.
Tests and lint run in CI.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Run the bar in a session and stop it (Priority: P1)

The user starts specbar in a Wayland session. It stays running and costs nothing while nothing
happens. Stopping it from a terminal or a session script ends it cleanly. No bar is visible yet.

**Why this priority**: every later milestone runs inside this process.

**Independent Test**: start it in a headless compositor, watch its wakeups, send it a signal.

**Acceptance Scenarios**:

1. **Given** a running compositor, **When** specbar starts, **Then** it keeps running and prints no
   error.
2. **Given** specbar is idle, **When** several seconds pass without events, **Then** it does not
   wake up.
3. **Given** specbar is running, **When** it receives SIGTERM or SIGINT, **Then** it exits with
   status 0 within one second.

### User Story 2 - Understand why the bar is gone (Priority: P1)

If specbar cannot reach the compositor, or loses it, it ends with a message that says so, instead of
hanging, spinning or crashing.

**Why this priority**: the constitution requires it, and a bar started from `autostart` has only its
log to explain itself.

**Independent Test**: start without a compositor; start in a throwaway compositor and kill it.

**Acceptance Scenarios**:

1. **Given** no compositor to connect to, **When** specbar starts, **Then** it prints one diagnostic
   line naming the problem and exits with a non-zero status.
2. **Given** specbar is running, **When** the compositor goes away, **Then** it prints one diagnostic
   line saying the connection was lost and exits with a non-zero status within one second.

### User Story 3 - Trust a change (Priority: P2)

A contributor, human or agent, gets the same formatting, lint and test verdict locally and on the
hosting service.

**Why this priority**: later milestones are written by agents, so automated checks are the guard.

**Independent Test**: run the three checks on a clean checkout.

**Acceptance Scenarios**:

1. **Given** a clean checkout, **When** the three checks run without a compositor or message bus,
   **Then** all pass.
2. **Given** a push or pull request, **When** CI runs, **Then** it runs the same three checks.

### Edge Cases

- The socket named in the environment does not exist, or refuses connections.
- The compositor dies while specbar is starting.
- SIGTERM arrives while specbar is still starting.
- The compositor reports a protocol error: same handling as a lost connection, with its message.
- There is no session bus: M0 does not use it, so specbar runs anyway.
- specbar is started with command line arguments, which it does not accept yet.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: specbar MUST connect to the compositor named by the standard Wayland environment and
  stay running.
- **FR-002**: specbar MUST wait for compositor messages, timers, sockets, signals and message bus
  traffic in a single event loop, with no periodic wakeups of its own.
- **FR-003**: On SIGTERM or SIGINT, specbar MUST leave the loop and exit with status 0.
- **FR-004**: A missing connection, a lost connection and a protocol error MUST each produce a
  diagnostic on standard error and exit status 1.
- **FR-005**: The way message bus traffic joins the event loop MUST be implemented and covered by an
  automated test that needs no bus daemon.
- **FR-006**: The project MUST build with stable Rust and have its dependency lock file committed.
- **FR-007**: CI MUST run the format check, the lint check with warnings as errors, and the tests.
- **FR-008**: Libraries for Wayland, rendering, text and D-Bus MUST be chosen and justified for the
  needs of the whole roadmap; only those used by M0 code are added as dependencies.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Over 10 idle seconds, the number of times specbar is woken is zero.
- **SC-002**: After SIGTERM, SIGINT or loss of the compositor, the process is gone within 1 second.
- **SC-003**: Every failure to reach or keep the compositor is explained by a message that names it.
- **SC-004**: All three checks pass on a clean checkout without a graphical session.

## Assumptions

- No surface, configuration file, logging framework or command line options in M0. Arguments are
  rejected with exit status 2.
- "Exit cleanly" on signals means status 0; loss of the compositor is a failure (status 1), also
  when the session itself is ending.
- A second SIGTERM or SIGINT needs no special handling; SIGKILL remains available.
- specbar does not restart or reconnect to a lost compositor; the session starts it again.
- CI cannot be run until the repository has a remote.
