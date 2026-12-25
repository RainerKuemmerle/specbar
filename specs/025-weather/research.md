# Research: Weather

Read on 2026-12-25.

## Sources

- API: <https://open-meteo.com/en/docs> (`/v1/forecast`, variables, `temperature_unit`,
  `wind_speed_unit`, `timezone=auto`, `forecast_hours`, the WMO code table; errors are status 400
  with `{"error": true, "reason": ...}`; current values come from 15-minute model data).
- Terms: <https://open-meteo.com/en/terms>. Free API: **non-commercial use only** (no
  subscriptions, advertising or commercial products), under 10 000 calls a day, 5 000 an hour and
  600 a minute, by IP address; no key, no account. Logs may hold coordinates and IP addresses,
  deleted after 90 days.
- Licence: <https://open-meteo.com/en/licence>. Data under CC BY 4.0: give credit, link the
  licence, say if changed; "You must include a link next to any location Open-Meteo data are
  displayed", e.g. `<a href="https://open-meteo.com/">Weather data by Open-Meteo.com</a>`. Some of
  the models it serves have their own licences (listed there).
- The format was checked with two requests for Greenwich (51.48, 0.00, `timezone=auto`): a
  forecast and a refused latitude.

## Decisions

- **Attribution**: a tooltip cannot hold a link, so it says "Weather data by Open-Meteo.com
  (CC BY 4.0)"; the documented configuration opens <https://open-meteo.com/> on a click; the docs
  and README link the site and the licence and say that values are rounded and the words and
  symbols are specbar's.
- **Request**: `current` (temperature, apparent temperature, humidity, wind, code, is_day),
  `hourly=precipitation_probability` with `forecast_hours=6` (to have the current hour as long as
  old data is shown), `daily` (code, max, min, precipitation probability, sunrise, sunset) with
  `forecast_days=5` (three days ahead also after midnight), `timezone=auto`, so that times are the
  place's and nothing about the machine's zone is sent.
- **Rounding**: two decimals, about 1 km, finer than the models' grids. Always.
- **Where the rate is kept**: a stamp written *before* the request, so that a killed or failing
  run counts too. `flock` keeps two runs from asking at once.
- **Waiting**: a second run waits up to 8 s for the one that asks, then shows what it brought.
- **Offline**: curl's statuses 5, 6 and 7 (name not resolved, no connection) mean that nothing
  reached the service: again after 2 minutes, so that a bar started before the network, or a
  resume, does not wait 15. Everything else waits 15 minutes.
- **Symbols**: Nerd Font weather glyphs, as the battery and volume use a Nerd Font; `SYMBOLS=unicode`
  for Unicode's. Drizzle and rain are the "rainy" and "pouring" glyphs.
- **Why not in the bar**: the roadmap; and a script is where a user can change the service.
