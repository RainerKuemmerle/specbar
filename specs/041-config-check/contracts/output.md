# Contract: output and statuses

## A mistake

```
FILE:LINE:COLUMN: error: KEY: what
  LINE | the line
       |     ^^^^
   = did you mean "name"?
```

`warning:` for a warning. COLUMN counts characters from 1. The last line of `--check` is
`specbar: FILE: N mistakes` (standard error) or `specbar: FILE: no mistakes[, N warnings]`
(standard output).

## Statuses of `--check`

| status | meaning |
|---|---|
| 0 | no mistake; there may be warnings |
| 1 | a mistake |
| 2 | wrong arguments |
| 3 | warnings and no mistake, with `--warnings-status` |

`--info` keeps status 1 for a bad file.
