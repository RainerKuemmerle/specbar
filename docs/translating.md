# Translating specbar

The words that specbar writes itself are in [translations/](../translations), one file for each
language. **All translations are machine-made.** No native speaker has
checked French, Spanish, Italian, Portuguese, Dutch or Polish yet.
Corrections are welcome.

The words of the [example scripts](../examples/scripts), which are separate programs, are in
[examples/scripts/translations](../examples/scripts/translations), in the same format.

## Adding or correcting a language

No programming is needed. To add one, copy `translations/de.toml` to `translations/CODE.toml`,
with the two or three letters of the language (`sv`, `cs`), translate the texts after the `=`,
and build specbar again. The file is picked up by itself. Do the same in
`examples/scripts/translations/`: the checks want both.

`translations/en.toml` is the original: every entry has its `text`, or one text for each
[plural form](#plurals), and says `where` it appears.

```ini
[language]
plural = "one_other"      # how numbers are counted, see below
locale = "de_DE"          # the month and day names of this language

[text]
battery_percent = "Akku {percent}\u00a0%"
volume_percent = "Lautstärke {percent}\u00a0%"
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

## Translations for scripts

A [script](configuration.md#scriptname) of your own is translated by a folder `translations`
beside it, with a file for each language in the format above. The bar reads the one of its
language and hands the texts over in the script's environment. [Which folder and which
language](configuration.md#a-script-and-the-bars-language) is in the configuration guide.

A complete example, in `~/.config/specbar/scripts/`. First `downloads.sh`, which has its English
words itself:

<!-- example: downloads.sh -->
```sh
#!/bin/sh
# How many files are in Downloads, or in the directory given.

# The text NAME as the bar hands it over, or else the English one.
word() { # NAME ENGLISH: sets `w`
    eval "w=\${SPECBAR_TR_$1:-}"
    [ -n "$w" ] || w=$2
}
# Which form a counted text takes: one, few, many or other.
form() { # NUMBER
    if [ -z "${SPECBAR_PLURAL:-}" ]; then
        [ "$1" -eq 1 ] && echo one || echo other
        return
    fi
    i=$1
    [ "$i" -lt 200 ] || i=$((100 + i % 100))
    case $(printf %s "$SPECBAR_PLURAL" | cut -c$((i + 1))) in
    o) echo one ;; f) echo few ;; m) echo many ;; *) echo other ;;
    esac
}

count=$(($(ls -- "${1:-$HOME/Downloads}" 2>/dev/null | wc -l)))
case $(form "$count") in
one) word files_one '{count} file in Downloads' ;;
few) word files_few '{count} files in Downloads' ;;
many) word files_many '{count} files in Downloads' ;;
*) word files_other '{count} files in Downloads' ;;
esac
# Put the number in. A text that says "one" may do without.
case $w in
*'{count}'*) w=${w%%'{count}'*}$count${w#*'{count}'} ;;
esac
# The text of the item, then that of its tooltip.
printf '%s\n%s\n' "$count" "$w"
```

Then `translations/de.toml` beside it:

<!-- example: translations/de.toml -->
```ini
[language]
plural = "one_other"
locale = "de_DE"

[text]
files = { one = "{count} Datei in Downloads", other = "{count} Dateien in Downloads" }
```

And in the configuration, with `"script:downloads"` in `panel.items`:

```toml
[script.downloads]
exec = "~/.config/specbar/scripts/downloads.sh"
interval = 60
```

Run by hand, the script speaks English; `SPECBAR_TR_files_other='{count} Dateien' sh downloads.sh`
tries a text out. In the bar, save `de.toml` and the script starts again with the new words.

### What the script is told

| Variable | Set | Value |
|---|---|---|
| `SPECBAR_LANG` | always | The language of the words handed over: `en`, `de`, … |
| `SPECBAR_PLURAL` | not in English | 200 letters, the form of each number 0 to 199 (`o` one, `f` few, `m` many, `x` other); of a number `n` from 200 on, that of `100 + n % 100` |
| `SPECBAR_DAYS` | not in English | The seven short day names from Sunday, separated by spaces |
| `SPECBAR_TR_NAME` | with a file | The text `NAME`; of a counted one `SPECBAR_TR_NAME_one` and so on |

### The files

- `translations/CODE.toml`, `CODE` the two or three letters of the language; there is no
  `pt_BR.toml`. English is in the script: an `en.toml` is not read, but is a good place to keep
  the originals, as the examples do.
- `[language]` names the [plural rule](#plurals) and the locale of the day names.
- A name in `[text]` is up to 64 letters, digits and `_`. A text is one line of up to 1024 bytes.
  A file is up to 64 KiB with up to 256 texts, 32 KiB together. What is wrong or too much is left
  out and [named on standard error](troubleshooting.md#a-script-speaks-english).
- The texts are plain: a script that prints JSON escapes them like any other text. Placeholders
  such as `{count}` are the script's to fill in; the bar does not check them here.
