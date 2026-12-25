# Contract: what a script of the bar is told

**Superseded** by [033](../../033-script-translations/contracts/script-environment.md): the words of
scripts are now beside the scripts.

| Variable | Set | Value |
|---|---|---|
| `SPECBAR_LANG` | always | The bar's language: `en`, `de`, … |
| `SPECBAR_PLURAL` | not in English | 200 letters, the form of each number 0 to 199 (`o` one, `f` few, `m` many, `x` other); of `n` from 200 on, that of `100 + n % 100` |
| `SPECBAR_DAYS` | not in English | The seven short day names from Sunday, separated by spaces |
| `SPECBAR_TR_NAME` | not in English | The word of the entry `script_NAME`; of a counted one `SPECBAR_TR_NAME_FORM` |

A script treats each as optional and has its English words itself. Words are plain text: a
script escapes them for JSON as any other text.
