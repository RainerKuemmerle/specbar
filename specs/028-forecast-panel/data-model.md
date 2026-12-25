# Contract: `panel` in a script's JSON (version 1)

```json
{"text": "13°", "panel": {
  "title": "Weather",
  "rows": [
    [{"glyph": "☁", "text": "13 °C", "large": true}],
    ["Overcast"],
    [],
    ["Sat", {"glyph": "☂", "text": "81 %", "align": "right"}]
  ],
  "footer": "Weather data by Open-Meteo.com (CC BY 4.0)"
}}
```

| Member | Value | Bound |
|---|---|---|
| `version` | `1`; may be left out | any other: no panel |
| `title` | string | 64 characters |
| `rows` | list of rows; a row is a list of cells; an empty row starts a new block | 32 rows, 8 cells |
| `footer` | string, `\n` for a new line | 256 characters, 4 lines |

A cell is a string, a number or an object: `text` (string or number, 64 characters), `glyph` (1 to
8 characters, no control character), `class` (64 bytes), `align` (`left` default, `center`,
`right`), `large` (boolean). Anything else is an empty cell, which keeps the columns.

A row of one cell spans the panel; the cells of longer rows stand in the block's columns.
Besides the names of the script's `states`, the class `dimmed` marks text of less weight.

All text is cleaned as the item's text is; newlines in a cell or title become spaces. A row that is
not a list is left out; what is over a bound is cut. A `panel` that is not an object, or ends up with
no title, no cell with something to show and no footer, is none. The whole line keeps its bound of
16 KiB (see `specs/020-scripts/`).

The weather record (`specs/025-weather/data-model.md`) gets `temp`, `code` and `day` in each of
`hours`; all optional.
