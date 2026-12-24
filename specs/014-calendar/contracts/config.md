# Contract: configuration of the calendar

All keys are optional. `docs/configuration.md` is the reference; this records the decisions.

`[clock]`: `command` default `"calendar"` (built in; `""` nothing; other text run by `sh -c`);
`timezone` (`""`: the system's); `tooltip_timezone` and `lines[].timezone` (`""`: `timezone`);
`locale` (`""`: English, as before).

`[calendar]`: `background` `"tooltip"`, `padding` `[6, 6]`, `font`, `header_font`,
`weekday_font` (`"UbuntuMono Nerd Font Mono 10"`), `color`, `dimmed_color`, `weekend_color`
(`"#e78284"`), `weekend` (`["saturday", "sunday"]`), `today_background` `"active"`,
`hover_background` `"item"`, `grid` `true`, `grid_color`, `week_numbers` (`"iso"`, `"us"`,
`"first-full-week"`, `"off"`), `week_color`, `first_weekday` (`"auto"` or an English day name),
`weekdays` (`"short"`, `"single"`, `"long"`, `"none"`), `date_format` `"%d.%m.%Y"`,
`locale` (`""`: `clock.locale`, else the system's), `timezone` (`""`: `clock.timezone`),
`clocks`: up to 8 tables of `label`, `timezone`, `format`.
