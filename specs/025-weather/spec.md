# Feature Specification: Weather

**Feature Directory**: `specs/025-weather` | **Created**: 2026-12-25 | **Status**: Draft
**Input**: Roadmap M14, "Weather": every box but the optional forecast panel.

## User Scenarios & Testing

1. **P1 Weather on the bar.** The user adds a script item, sets the coordinates of their place and
   sees a symbol and the temperature. *Test*: with a recorded answer the item shows both.
2. **P1 Forecast in the tooltip.** Words for the weather, felt temperature, wind, humidity, chance
   of rain, sunrise and sunset, the next three days, and who the data is from. *Test*: as 1.
3. **P1 Considerate and private.** Nothing is sent until coordinates are set; then only rounded
   coordinates and units, at most once in 15 minutes. *Test*: count the requests of many runs,
   bar restarts included.
4. **P2 Without a network.** The last weather stays, visibly old, for three hours; nothing on the
   bar looks like a failure, also right after a suspend. *Test*: fail the requests and move the clock.

### Edge Cases

No coordinates or invalid ones; a needed program missing; an answer that is malformed, truncated,
huge, has wrong types or lacks values; the service refusing; night; a new day since the data was
fetched; clock set back; cache not writable; several runs at once.

## Requirements

- **FR-001** An example script for `[script.NAME]` shows a weather symbol and the temperature.
- **FR-002** Symbols differ for sun, clear night, partly cloudy (by day and night), cloud, fog,
  drizzle, rain, snow and thunderstorm, chosen from the WMO weather code. A choice of plain
  Unicode symbols serves those without a Nerd Font.
- **FR-003** The tooltip has what scenario 2 lists and the credit the data's licence asks for.
- **FR-004** The place is given only by the user, as coordinates. Without valid ones the item says
  so and nothing is sent. Coordinates are rounded to two decimals before they leave.
- **FR-005** Temperature in Celsius or Fahrenheit; wind in km/h, m/s or mph. Times are those of
  the place.
- **FR-006** At most one request in 15 minutes for one place and choice of units, whether it
  succeeds or not, across restarts, reloads and concurrent runs. Exception: an attempt that never
  reached the service (name not resolved, no connection) may be repeated after 2 minutes.
- **FR-007** The last good answer is kept in the user's cache directory. Older than 30 minutes it
  is shown dimmed with its age; older than 3 hours, or with none, the item shows a dimmed "no
  weather" mark whose tooltip says why. A failure never ends the script with an error.
- **FR-008** The answer is untrusted: bounded to 64 KiB, checked value by value, and none of it
  is evaluated by a shell. An unusable answer counts as a failed request.
- **FR-009** A missing program is named in the item's tooltip.
- **FR-010** The script module lets a script choose its symbol (`glyph` in its JSON) and dims an
  item of class `stale`. Existing scripts and configurations behave as before.
- **FR-011** The bar itself never goes online.
- **FR-012** README and `docs/` say what is sent where, the free service's non-commercial terms
  and attribution, and show a screenshot with made-up data.

## Success Criteria

- **SC-001** An hour of runs once a minute sends the service at most four requests.
- **SC-002** Without coordinates, no request at all.
- **SC-003** No input from the network makes the script fail, hang past its time-out or run
  anything.
- **SC-004** Setting it up takes copying one file and at most eight lines of configuration.

## Assumptions

- The forecast panel (optional in the roadmap) is not built.
- `curl` and `jq` are needed; both are common, neither becomes a dependency of the package.
- Words are English, as the rest of the bar.
- Nerd Font symbols are the default, as for the bar's battery and volume.
