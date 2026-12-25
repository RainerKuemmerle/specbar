# Contract: what a script is told

Extends [031's](../../031-translations/contracts/script-environment.md), which holds unchanged for a
script without `translations`.

With `translations`, let **L** be the script's language (FR-003):

| L | `SPECBAR_LANG` | `SPECBAR_PLURAL`, `SPECBAR_DAYS` | `SPECBAR_TR_*` |
|---|---|---|---|
| English | `en` | unset | none |
| one specbar has, file usable | L | from the file's `[language]`, else specbar's | specbar's, the file's over them |
| one specbar has, no usable file | L | specbar's | specbar's |
| one specbar lacks (file usable) | L | from the file; `PLURAL` `one_other` and no `DAYS` if not said | the file's only |

So `SPECBAR_LANG` is the language of the words handed over. For L which specbar has, it is also the
bar's language: nothing changes for a script that relied on that. It differs only where the script
has a language of the user's that specbar lacks.
