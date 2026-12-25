# Feature Specification: Volume panel

**Feature Branch**: `main` | **Created**: 2026-12-25 | **Status**: Draft

**Input**: roadmap M13: a small panel beside the volume icon, so that everyday changes need no
`pavucontrol`. Builds on [012-volume](../012-volume/spec.md).

## User Scenarios & Testing

### User Story 1 - The output's volume in a panel (P1)

1. **When** the volume icon is left clicked, **then** a panel opens beside it: a slider for the
   default output, its percentage and a mute button.
2. **When** the icon is clicked again, something else is clicked, or Escape is pressed, **then** it
   closes; the click does nothing else.
3. **When** the slider is clicked or dragged, **then** the volume follows, between 0 and
   `volume.max`, keeping the balance. A drag goes on outside the panel until the button is released.
4. **When** the wheel turns over the slider's row, **then** the volume changes by `step` per notch.
5. **When** Left or Right is pressed, **then** the slider the keyboard is on (the output's at first)
   changes by `step`; holding the key repeats.
6. **When** the mute button is clicked, **then** mute is toggled.
7. **When** Up or Down is pressed, **then** a mark moves over the panel's controls (mute buttons,
   sliders, devices, mixer entry); Enter or Space activates the marked one, `m` toggles mute of
   the marked section, and Home and End set a slider to 0 and `volume.max`.
8. **Given** a server that answers slowly, **then** no more than one change is under way, the last
   one wins, and the slider never jumps back.

### User Story 2 - Choose the output (P1)

1. **Given** the panel, **then** it lists the outputs by name, the default one marked.
2. **When** another is clicked, **then** it becomes the default and what programs are playing moves
   to it.
3. **When** a device appears or goes while the panel is open, **then** the list follows, and no
   click lands on another device than the one aimed at.

### User Story 3 - The microphone (P1)

1. **Given** an input device, **then** the panel has a second section for the microphone with the
   same slider, mute button and list; the outputs' monitor sources are not listed.
2. **When** a microphone is chosen, **then** it becomes the default and programs that record from a
   microphone move to it.
3. **Given** no microphone, **then** the section is left out.

### User Story 4 - Live, and the full mixer (P2)

1. **When** volume, mute, default or devices change by anything, **then** the open panel follows.
2. **Given** `volume.mixer_command` (default `pavucontrol`), **then** the panel ends in "Open mixer",
   which runs it and closes the panel; with `""` there is no such entry.
3. **Given** the output or the server goes, **then** the panel closes with the icon.

### User Story 5 - Microphone in use (P2)

An item `microphone-in-use`, not shown by default.

1. **Given** no program recording, **then** nothing is shown, not even spacing.
2. **When** a program records from a microphone, **then** an icon appears; its tooltip names the
   programs; it goes when the last one stops.
3. **When** it is left clicked, **then** the microphones being recorded from are muted, or, if all
   are muted already, unmuted. A muted one has its own icon and colour, and stays shown.
4. Recording what is being played (a monitor source), a paused stream and the level meters of
   mixers do not count.

### Edge Cases

- No server, or no output: no icon, no panel. A server restart closes the panel.
- More devices than fit: each list shows a part and scrolls with the wheel.
- Empty, huge, unprintable or duplicate device and program names; absurd numbers of devices or
  streams; a malformed list: bounded, cleaned, never a crash.
- The bar, output or configuration changes while the panel is open or mid-drag: it closes and
  nothing is left behind.

## Requirements

- **FR-001** The panel works on all four edges and at fractional scales, and stays on the screen.
- **FR-002** Colours come from the theme; the panel looks like the menus.
- **FR-003** While the panel is closed the bar asks and is told no more than before, and has no
  timer for it. The item `microphone-in-use`, if shown, is told of recording streams and inputs.
- **FR-004** `volume.command`, if set, runs on a left click instead of opening the panel.
- **FR-005** Documented, with a screenshot.

## Success Criteria

- Volume, mute and device of output and microphone can be changed without starting another program.
- An idle bar with the panel closed is woken as often as before.
- Nothing in tests or the rig reaches the desktop's sound server, and nothing is recorded.

## Assumptions

- **The click, for configurations that exist.** `volume.command` now defaults to `""`, and `""` means
  "open the panel". A configuration that does not set it gets the panel. One
  that sets a command, such as `"pavucontrol"` copied from an example, keeps running it, and has
  no panel until the line is removed. One that set `""` to make the click do nothing now opens the
  panel. All still load. `mixer_command` is a new key, apart from `command`, so that "what a click
  does" and "what Open mixer runs" can be said separately.
- "What is playing moves": programs' playback streams. Streams the server makes itself (loopbacks
  and the like, which have no program) stay where they are.
- The microphone section and the in-use item need no configuration of each other; the item works
  without `volume` in `panel.items`.
- A level meter is a recording stream of a known mixer (pavucontrol, GNOME's, KDE's) or one that
  asks for peaks only.
- A volume for each program that plays (optional in the roadmap) is left out unless it stays small
  once all else is done and checked.
- Ports of a device (speakers or headphones on one card) are not listed; `pavucontrol` has them.
