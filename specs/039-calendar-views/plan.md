# Implementation Plan: Three months and a whole year in the calendar

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-26

## Summary

The month's table becomes a block that is drawn once or several times. No new dependency,
protocol, timer or surface.

## Constitution Check

Lean: nothing runs while closed; the popup's buffers go with it. IPC: nothing new. Tests ship
with the change. No deviation.

## Design

- `src/calendar/mod.rs`: `Months` (one, three, twelve), which months each shows, and its step.
- `src/calendar/view.rs`: `geometry` (one month, as before) and `fit` (several, within the room).
- `src/config.rs`: `ClockClick::Calendar(Months)`, `middle_command`, `right_command`.
- `src/wayland/app/calendar.rs`: the room beside the bar, the buttons, switching, the step.
- `src/text.rs`: shaped short lines are kept, at most 1024.
- `src/paint.rs`: boxes are filled in place; a test holds it to tiny-skia's result.
