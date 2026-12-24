# Feature Specification: Volume

**Created**: 2026-12-24 | **Status**: Implemented features are ticked in tasks.md | **Input**:
roadmap M7.5, volume part. Not in the tint2rc; the reference is the waybar `pulseaudio` module.

## User Scenarios & Testing

### User Story 1 - See the volume (P1)

A panel item `volume` shows level and mute state of the default output.

1. **Given** a default output, **then** an icon shows low, medium or high; another one when muted,
   another for a bluetooth output.
2. **When** level, mute state or the default output change (by anything), **then** the icon and an
   open tooltip follow without delay.
3. **Given** the pointer on it, **then** the tooltip gives the device's description, the percentage
   and "muted" where it applies.
4. **Given** `percentage = true`, **then** the number is shown under the icon.

### User Story 2 - Change the volume (P1)

1. **When** the wheel turns up or down over the icon, **then** the volume changes by `step`
   (5 %) per notch, on all channels, keeping their balance.
2. Scrolling up stops at `max` (100 %). A volume already above it is not lowered by scrolling up.
3. **When** the icon is middle clicked, **then** mute is toggled.
4. **When** it is left clicked, **then** `command` (`pavucontrol`) runs, with an activation token.
5. Fast scrolling sends no more than one change at a time and the shown value never jumps back.

### User Story 3 - No or a misbehaving sound server (P2)

1. **Given** no sound server, or none with an output, **then** nothing is shown, not even spacing,
   and the bar runs; the volume appears when the server does.
2. A server restart, a disappearing device and malformed, truncated, huge, unknown or missing
   replies never end the bar.

## Requirements

- **FR-001** Works with PipeWire's PulseAudio server and with PulseAudio, over the local socket.
- **FR-002** `volume` is not in the built-in `panel.items`: the defaults mimic the tint2rc.
- **FR-003** Look, step, maximum and command are configurable.
- **FR-004** No polling; redraws only if the icon, colour or number change. Nothing is connected
  unless `volume` is in `panel.items`.

## Success Criteria

- An idle bar with the volume is not woken while the sound server is quiet.
- One connection, however many monitors.
- Tests and the rig never reach the desktop's sound server.

## Assumptions

- The percentage is that of the loudest channel, as pavucontrol shows it (waybar shows the mean).
- Scrolling while muted changes the level and stays muted.
- Only local (Unix socket) servers: `PULSE_SERVER` with a `tcp:` address only shows nothing.
  `client.conf` is not read.
- Only the output (sink); microphones are out of scope.
- A right click does nothing.
- waybar shows a crossed-out speaker below 50 %, which looks like "muted"; specbar's default
  glyphs are speaker icons with 1 to 3 waves instead.
