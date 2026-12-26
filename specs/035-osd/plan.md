# Implementation Plan: On-screen display

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-26

## Summary

The bar already hears of the sound and the backlight. A module without Wayland decides which of
what it hears is news and lays the display out; a small Wayland part owns one layer surface and
one monotonic timer, both only while it is shown. No new dependency, protocol or service.

## Constitution Check

Lean: nothing polled; the timer runs only while something is shown, which it must to go away;
off by default, and the server is asked for the default input only when the microphone is
named. IPC: the source's description is read by the parser of the lists, with its bounds, and
the loss of the server only forgets. Standard protocols only (layer shell). Tests ship with the
change. No deviation.

## Design

- **News** (`src/osd.rs`, `Watched`): per output, input and backlight, the device and its
  reading. Shown only if the same device reads differently. A new or returned device is only
  remembered.
- **Own changes**: what is shown of a device with an unconfirmed change is the bar's own, so the
  level (or mute) is not news while asked for, nor at the look where that ends: hardware with few
  steps confirms a neighbouring value. Level and mute separately, so that a mute key is seen
  while a level is pending. The backlight tells when its call has ended.
- **Sound**: `Want::input` asks for the default source alone (`GET_SOURCE_INFO`); `volume::want`
  is the one place that says what is wanted. A reload changes what is asked on the connection
  there is.
- **Surface**: layer `overlay`, anchored to one edge or none, exclusive zone 0 so that it keeps
  clear of bars, no keyboard interactivity, empty input region. Fractional scale as a bar's.
  Destroyed with its buffers when the time is up.
- **Look**: symbols the bar draws (no font needed), rectangles for the level, the percentage.
  No new words.

## Project Structure

`src/osd.rs`, `src/wayland/app/osd.rs`, `src/config.rs`, `src/volume/`, `src/brightness/mod.rs`,
`src/wayland/app/{volume,power,reload}.rs`, `tests/osd.rs`, `tests/common/{backlight,pulse}.rs`.
