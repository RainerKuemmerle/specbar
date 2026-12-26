# Plan: Horizontal battery

- `config.rs`: `Orientation` and `battery.orientation`.
- `symbols.rs`: `Symbol::Lying`, made by `Symbol::lying()` from the three upright symbols, and
  `lying_size()`. Both are independent of the bar, for the on-screen display later. The upright
  drawing is not changed; what both do after the filling is shared.
- `layout.rs`: turns a drawn battery's mark and gives its item the size. A glyph is left alone.
- No change to `app.rs` or `sizes.rs`: the size follows the line of `battery.font`, which follows
  `panel.size`.

## Constitution

No new dependency, timer, protocol or IPC (I to III). Tests ship with the change (IV).
