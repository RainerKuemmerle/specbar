# Data: Weather

Directory `${XDG_CACHE_HOME:-~/.cache}/specbar/`, private (mode 700 when made). `KEY` is
`weather-LAT_LON-TEMP-WIND` with rounded coordinates.

| File | Content |
|---|---|
| `KEY.json` | The last good answer as a record: `at` (epoch s), `offset` (s east of UTC), `temp`, `feels`, `humidity`, `wind`, `code`, `day`, `hours` of `{t, p}`, `days` of `{d, code, max, min, p, rise, set}` |
| `KEY.tried` | `EPOCH KIND` of the last request; `KIND` is `ok`, `offline`, `refused` or `failed` |
| `KEY.lock` | For `flock` |

`temp` and `code` must be there and in range, else the answer is unusable. Any other value that is
missing, of the wrong type or out of range is left out of the tooltip.

A request is due: without a stamp; 900 s after it (120 s if `offline`); if the stamp lies in the
future. Age of the record: up to 30 min shown plain, up to 3 h `stale`, then not shown.
