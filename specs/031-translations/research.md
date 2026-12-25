# Research

- **Words in scripts.** Chosen: one environment variable per word. Alternatives: tables inside
  each script (translators would edit shell, and a new language is eight places); a file the bar
  writes out (state on disk, cleanup); one JSON variable (four scripts have no `jq`).
- **LANGUAGE.** As gettext: ignored when the locale is `C`, else it comes first. Where none of its
  entries has a translation, the locale's language is taken rather than English.
- **French spaces.** U+00A0 before a colon, U+202F before `%`. Both break nowhere in the
  tooltip's wrapping; the script item's wrapping splits at any space, so no translated text goes
  into an item.
