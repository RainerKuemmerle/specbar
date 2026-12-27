# Plan: Better checking of the configuration

## Constitution check

Event-driven: the sign follows the watch of the files that was there; no timer. No new dependency
(`rustix` gets its `pty` feature for one test). Tests ship with the change.

## Structure

- `config/form.rs`: every mistake of form, from the spanned TOML tree.
- `config/read/`: the reading methods collect mistakes of meaning and go on; `check.rs` is the
  check, `warn.rs` the warnings.
- `config/report.rs`: the one collector and printer; `suggest.rs`: "did you mean".
- `config/shape.rs`: the keys and kinds that the types read, for the schema and the tests.
- `check.rs`: `--check`; `info.rs` uses it.
- `wayland/app/reload.rs` keeps what the sign says; `layout::sign` and `Symbol::Alert` draw it.
- `tests/schema.rs` makes `schema/specbar.schema.json`.
