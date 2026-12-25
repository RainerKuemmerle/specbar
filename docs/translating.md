# Translating specbar

The words that specbar writes itself are in [translations/](../translations), one file for each
language. **All translations are machine-made.** German waits for the maintainer's review, and
no native speaker has checked French, Spanish, Italian, Portuguese, Dutch or Polish yet.
Corrections are welcome.

## Adding or correcting a language

No programming is needed. To add one, copy `translations/de.toml` to `translations/CODE.toml`,
with the two or three letters of the language (`sv`, `cs`), translate the texts after the `=`,
and build specbar again. The file is picked up by itself.

`translations/en.toml` is the original: every entry has its `text` and says `where` it appears.

```ini
[language]
plural = "one_other"      # how numbers are counted, see below
locale = "de_DE"          # the month and day names of this language

[text]
battery_percent = "Akku {percent}\u00a0%"
script_updates_count = { one = "{count} Aktualisierung", other = "{count} Aktualisierungen" }
```

- Keep the **keys** (left of `=`) as they are.
- Keep every **placeholder** such as `{percent}`; put it wherever your language wants it. In a
  form that means exactly one (`one` of `one_other`, `polish` and `czech`) `{count}` may go.
- `\u00a0` is a space where a line must not break, `\u202f` a narrow one (French before `%`).
  Percent signs and units are part of the text: write them as your language does.
- Use the words of the usual desktops (GNOME, KDE, Xfce) rather than translating word for word.
- Words in capitals, such as `TEMPERATURE` or `weather.sh`, are names that stay.

### Plurals

A counted entry has one text per form, as [CLDR](https://cldr.unicode.org/) names them for whole
numbers:

| `plural` | Forms | Languages, for example |
|---|---|---|
| `one_other` | `one` (1), `other` | English, German, Spanish, Italian, Portuguese, Dutch, Swedish |
| `french` | `one` (0 and 1), `other` | French |
| `polish` | `one` (1), `few` (2–4, 22–24…), `many` | Polish |
| `east_slavic` | `one` (1, 21…), `few`, `many` | Russian, Ukrainian |
| `czech` | `one` (1), `few` (2–4), `other` | Czech, Slovak |
| `none` | `other` | Japanese, Chinese |

A language that fits none of these needs a new rule in `src/i18n.rs`.

## Checking

```sh
cargo test --test translations    # names every missing, unknown or broken entry
scripts/translations.py de        # a table: key, English, German, where it appears
scripts/translations.py all       # all languages side by side
```

An entry that is missing or broken is shown in English; it never stops the bar. To see a
language, set `language = "de"` in the [configuration](configuration.md#language). Look at the
tooltips, the application menu and the volume panel: a long word may be cut where a shorter one
fitted.

## What a script is told

The entries `script_…` are the words of the [example scripts](../examples/scripts), which are
separate programs. The bar hands them over in the environment of each
[script](configuration.md#a-script-and-the-bars-language):

| Variable | Set | Value |
|---|---|---|
| `SPECBAR_LANG` | always | The bar's language: `en`, `de`, … |
| `SPECBAR_PLURAL` | not in English | 200 letters, the form of each number 0 to 199 (`o` one, `f` few, `m` many, `x` other); of a number `n` from 200 on, that of `100 + n % 100` |
| `SPECBAR_DAYS` | not in English | The seven short day names from Sunday, separated by spaces |
| `SPECBAR_TR_NAME` | not in English | The text of the entry `script_NAME`; of a counted one `SPECBAR_TR_NAME_one` and so on |

A script has its English words itself and takes one of these only if it is set. The texts are
plain: a script escapes them for JSON like any other text.
