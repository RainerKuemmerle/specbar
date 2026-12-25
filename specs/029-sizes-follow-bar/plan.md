# Implementation Plan: Sizes that follow the bar

**Spec**: [spec.md](spec.md) | **Date**: 2026-12-25

## Summary

The defaults are built for a bar's thickness and direction, and the file is applied over them, so
"what is set wins" needs no flags. The rule is one small module, `src/sizes.rs`. No new
dependency.

## Constitution check

Lean and event-driven: no timers or polling; line metrics are now cached in `Text`, which replaces
seven caches in `App`. No IPC change. Tests with the change. No deviation.

## Design

- `sizes::Sizes { size, horizontal }`: `length(n)` = n·size/42 rounded half up, at least 1 for n > 0,
  capped where the key has a maximum; `points(p)` = p·size/42 rounded to half points, not below
  `min(p, 6 or 7.5)`. At 42 both are the identity.
- `Config::themed` takes a `Sizes` and passes the default of everything on the bar through it.
  Parsing then applies the file as before.
- A font in the file is `FontSpec { family, size: Option }`; without a size only the family is
  replaced (bar) or the default size stays (popups). Clock lines without a size take the size of
  the built-in line at their place (vertical: 8 first, then 9; horizontal: 9).
- `[[monitor]]`: for every section whose size or direction differs from the general panel's, the
  file is applied once more over defaults of that section, and kept in `Monitor`. `for_monitor`
  returns it with the section's panel. No recursion: the inner pass does not build sections.
- `App` draws each bar with its section's `Config`: metrics, button faces, `+N`, tray icon size
  (the largest) included.
- Clock lines that follow are marked (`Line::fit`). `sizes::fit` (pure; it is given a measure)
  makes them fit a vertical bar other than 42. `Content` carries the fitted fonts.
- The volume panel caps its glyph at 16 pt; a volume or microphone font that follows would shrink
  it in a thin bar, so the panel takes 16 pt for a font that follows.

## Research

- **Scale everything by one factor, or per-module rules?** One factor. The bar at 42 is in
  proportion, so its multiples are.
- **Popups**: they are read, not aimed at along a thin strip; a thin bar must not make menus
  unreadable. They keep their sizes.
- **Horizontal**: the height allows larger text than a narrow vertical bar, hence the higher floor.
- **Why not 42 for fitting**: a long localised date is cut at 42 today; FR-007.
- **Flags instead of rebuilding**: a flag per key and a second pass over about 40 fields; rebuilding
  reuses the parser and cannot forget a key.
- **`examples/config.toml`**: followed lengths are commented out with their value at 42; fonts are
  written as family alone. A test loads it with `size = 72` and compares with the defaults of 72,
  so nothing in it pins a size.

## Structure

`src/sizes.rs` (new), `src/config.rs`, `src/layout.rs`, `src/text.rs`, `src/wayland/app*.rs`,
`src/volume/view.rs`, `tests/{config,docs,monitors,reload}.rs`, docs, `scripts/screenshots.sh`.
