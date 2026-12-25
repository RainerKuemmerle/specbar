# Contract: a translation file

`translations/CODE.toml`, `CODE` of two or three lower-case letters.

```toml
[language]
plural = "one_other"      # one_other | french | polish | east_slavic | czech | none
locale = "de_DE"          # of month and day names, a glibc locale

[text]
battery_percent = "Akku {percent} %"
script_updates_count = { one = "{count} Aktualisierung", other = "{count} Aktualisierungen" }
```

In `en.toml` each entry is a table: `battery_percent = { where = "…", text = "…" }`, a counted one
`{ where = "…", one = "…", other = "…" }`.

Rules, the same for every language: only keys of `en.toml`; a text has exactly the placeholders
of the English one; a counted entry has exactly the forms of the rule (`one_other`: one, other;
`french`: one, other; `polish`, `east_slavic`: one, few, many; `czech`: one, few, other; `none`:
other); no control characters; not empty. In a form that stands for one number only (`one` of
`one_other` and `polish`), `{count}` may be left out. A broken entry is not used.
