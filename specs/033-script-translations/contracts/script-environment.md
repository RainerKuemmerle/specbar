# Contract: what a script is told

Replaces the variables of
[031's](../../031-translations/contracts/script-environment.md): the bar has no words for scripts.

Without a translations folder: `SPECBAR_LANG` is the bar's language, and in a translation
`SPECBAR_PLURAL` and `SPECBAR_DAYS` are those of the bar.

With one, let **L** be the script's language (FR-004):

| L | `SPECBAR_LANG` | `SPECBAR_PLURAL`, `SPECBAR_DAYS` | `SPECBAR_TR_*` |
|---|---|---|---|
| English | `en` | unset | none |
| one specbar has, file usable | L | from the file's `[language]`, else specbar's | the file's |
| one specbar has, no usable file | L | specbar's | none |
| one specbar lacks (file usable) | L | from the file; `PLURAL` `one_other` and no `DAYS` if not said | the file's |

So `SPECBAR_LANG` is the language of the words handed over. It differs from the bar's only where
the script has a language of the user's that specbar lacks.
