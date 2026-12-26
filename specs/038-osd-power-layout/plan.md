# Implementation Plan: Mains power and keyboard layout on the on-screen display

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-26

## Summary

Both are already heard of: UPower by the battery item, the layouts by the keyboard item. The
display asks for the same, decides what is news and draws it. No new dependency, protocol or
service.

## Constitution Check

Lean: off by default, nothing polled, a timer only while a change is waited out or shown. IPC:
standard UPower; the layouts are the fork's, as for the item, and absent elsewhere. Text from
outside is cleaned and bounded. Tests ship with the change. No deviation.

## Design

- `src/osd.rs`: `Mains` (a change of `OnBattery` from a known state, waited out), `Shown` as a
  level or a layout's two names.
- `src/wayland/app/battery.rs`: `wanted`, commands only with the item, `power_shown`.
- `src/ipc/`: an event says whether it is a switch and which keyboard; the client keeps `switched`
  and, for the bar's own switches, sends `GET_INPUTS` after the reply as a barrier.
- `src/wayland/app/{osd,reload}.rs`, `src/wayland/app.rs` (`ipc_use`), `src/config.rs`.
