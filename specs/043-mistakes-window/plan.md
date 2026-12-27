# Implementation Plan: The mistakes of the configuration in a window

- `config/report.rs`: a finding's parts (`at`, `words`, `code`, `hint`), from which `--check` writes
  its text and the window is laid out. One source for both.
- `mistakes.rs` (no Wayland): what is kept of a report (`List`, bounded) and its layout (`view`).
- `scene.rs`, `paint.rs`: `Op::Carets`; `text.rs`: `Text::span`, where characters of a line are
  drawn.
- `i18n.rs`: `Words::counted`, the first counted texts of the bar's own.
- `wayland/app/mistakes.rs`: the grab popup, modelled on the script panel.
- `wayland/app/reload.rs`: the trouble carries the list, also when the written message is the same.

## Constitution check

- **Lean**: no timer and no wakeup while the window is open and nothing changes; nothing is kept
  once the file is right. No new dependency.
- **Robust**: the file's text and path are untrusted: cleaned by `report::clean`, bounded in
  number, length and lines.
- **Upstream**: only `xdg_popup`, as the other popups.
- **Tests**: view and drawing units; the popup against the fake compositor.
