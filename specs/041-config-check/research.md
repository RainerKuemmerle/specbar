# Research

## All mistakes, although serde stops at the first

A file without mistakes is read by `toml::from_str` as before, so it cannot read differently. Only
when that fails is the spanned tree of the TOML crate read in small parts (each table at the top;
each `[button.NAME]`, `[script.NAME]`, background and `[[monitor]]` on its own). What serde names
as wrong is taken out of its part, which is read again until it is good; unknown keys of a table go
at once. The parts that are left are read as usual, so the mistakes of meaning are found too.

Rejected: a reader of our own for every key (the types would be said twice), and another crate.

## No mistake that follows from another

- Whether a button, script, background or colour name exists is asked of the file's tree, so one
  whose table is wrong still exists.
- A table that lacks a key because the key was taken out, or written wrongly, is not told of it.
- With a theme that cannot be read, unknown colour names are not told.
- Warnings are looked for only in a file without mistakes.

## Words

The bar's own words on the sign are translated. The details of a mistake are English, as all
messages on standard error are.

## The sign

It lies over the start of the bar (top or left end) rather than taking room, so nothing moves and
a full or thin bar shows it too. It covers a part of the first item while the file is wrong.

## The schema

Its keys and kinds come from `config::shape()`, which asks the types that read the file; ranges
and descriptions come from the tables of `docs/configuration.md`, and a test checks each range
against the reader. JSON Schema cannot say that a named button, script, background or colour
exists, that a time zone or theme file is there, that `panel.size` and `panel.width` exclude each
other, or that `timeout` needs an `interval`.

## Suggestions

Case and `-`/`_` first, then a restricted Damerau-Levenshtein distance of at most 0 to 3 by the
length of the word. A key that is known in another table is named with that table.
