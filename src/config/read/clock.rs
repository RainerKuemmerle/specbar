//! `[clock]` and `[calendar]`, with their zones and locales.

use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use toml::Spanned;

use super::Reader;
use crate::calendar::Months;
use crate::config::defaults::WORLD_CLOCK_FORMAT;
use crate::config::report::Help;
use crate::config::suggest::nearest;
use crate::config::tables::{FileCalendar, FileClock, FileLine};
use crate::config::{Calendar, Clock, ClockClick, Line, WorldClock};
use crate::locale::Names;

/// More further clocks than this do not fit under a month.
const MAX_CLOCKS: usize = 8;

impl Reader<'_> {
    /// Returns the zone of `clock.timezone`, which the calendar inherits.
    pub(super) fn clock(&self, clock: FileClock, target: &mut Clock) -> Option<TimeZone> {
        if let Some(name) = clock.background
            && let Some(found) = self.background("clock.background", name)
        {
            target.background = found;
        }
        if let Some(padding) = clock.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(spacing) = clock.spacing {
            target.spacing = spacing.0;
        }
        self.colour("clock.color", clock.color, &mut target.color);
        for (key, command, target) in [
            ("command", clock.command, &mut target.command),
            (
                "middle_command",
                clock.middle_command,
                &mut target.middle_command,
            ),
            (
                "right_command",
                clock.right_command,
                &mut target.right_command,
            ),
        ] {
            let Some(command) = command else {
                continue;
            };
            match clock_click(command.get_ref()) {
                Some(click) => *target = click,
                None => {
                    let what = "expected \"calendar\", \"calendar:3\", \"calendar:12\", \"\" \
                                or a command";
                    self.mistake(command.span(), &format!("clock.{key}"), what.into());
                }
            }
        }
        let common = self.zone("clock.timezone", clock.timezone, &None);
        target.tooltip_zone = self.zone("clock.tooltip_timezone", clock.tooltip_timezone, &common);
        target.names = self.locale_names("clock.locale", clock.locale);
        for line in target.lines.iter_mut().chain(&mut target.horizontal_lines) {
            line.zone = common.clone();
        }
        if let Some(format) = clock.tooltip {
            target.tooltip = format.0;
        }
        if let Some(lines) = clock.lines
            && let Some(lines) = self.clock_lines("clock.lines", lines, &target.lines, &common)
        {
            target.lines = lines;
        }
        if let Some(lines) = clock.horizontal_lines {
            let built_in = &target.horizontal_lines;
            let key = "clock.horizontal_lines";
            if let Some(lines) = self.clock_lines(key, lines, built_in, &common) {
                target.horizontal_lines = lines;
            }
        }
        common
    }

    /// `common` and `clock` give the clock's zone and locale, for where there is no key.
    pub(super) fn calendar(
        &self,
        table: FileCalendar,
        common: &Option<TimeZone>,
        clock: &Clock,
        target: &mut Calendar,
    ) {
        target.zone = self.zone("calendar.timezone", table.timezone, common);
        target.names = match self.locale_names("calendar.locale", table.locale) {
            Some(names) => Some(names),
            None => clock.names.clone(),
        };
        for (value, field, key) in [
            (table.background, &mut target.background, "background"),
            (
                table.header_background,
                &mut target.header_background,
                "header_background",
            ),
            (
                table.label_background,
                &mut target.label_background,
                "label_background",
            ),
            (
                table.today_background,
                &mut target.today_background,
                "today_background",
            ),
            (
                table.hover_background,
                &mut target.hover_background,
                "hover_background",
            ),
        ] {
            if let Some(name) = value
                && let Some(found) = self.background(&format!("calendar.{key}"), name)
            {
                *field = found;
            }
        }
        for (value, field) in [
            (table.font, &mut target.font),
            (table.header_font, &mut target.header_font),
            (table.weekday_font, &mut target.weekday_font),
        ] {
            if let Some(font) = value {
                font.set(field);
            }
        }
        for (key, value, field) in [
            ("color", table.color, &mut target.color),
            ("dimmed_color", table.dimmed_color, &mut target.dimmed_color),
            (
                "weekend_color",
                table.weekend_color,
                &mut target.weekend_color,
            ),
            ("week_color", table.week_color, &mut target.week_color),
            ("grid_color", table.grid_color, &mut target.grid_color),
        ] {
            self.colour(&format!("calendar.{key}"), value, field);
        }
        if let Some(padding) = table.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(weekend) = table.weekend {
            target.weekend = weekend.into_iter().map(Weekday::from).collect();
        }
        if let Some(grid) = table.grid {
            target.grid = grid;
        }
        if let Some(numbers) = table.week_numbers {
            target.week_numbers = numbers.into();
        }
        if let Some(first) = table.first_weekday {
            target.first_weekday = first.into();
        }
        if let Some(weekdays) = table.weekdays {
            target.weekdays = weekdays;
        }
        if let Some(format) = table.date_format {
            target.date_format = format.0;
        }
        if let Some(clocks) = table.clocks {
            if clocks.get_ref().len() > MAX_CLOCKS {
                let what = format!("expected at most {MAX_CLOCKS} clocks");
                self.mistake(clocks.span(), "calendar.clocks", what);
            }
            target.clocks = clocks
                .into_inner()
                .into_iter()
                .map(|clock| {
                    let inherited = target.zone.clone();
                    WorldClock {
                        label: clock.label,
                        zone: self.zone("calendar.clocks.timezone", clock.timezone, &inherited),
                        format: clock
                            .format
                            .map_or_else(|| WORLD_CLOCK_FORMAT.to_owned(), |f| f.0),
                    }
                })
                .collect();
        }
    }

    /// The lines of a clock that the key `key` lists.
    fn clock_lines(
        &self,
        key: &str,
        lines: Spanned<Vec<FileLine>>,
        built_in: &[Line],
        common: &Option<TimeZone>,
    ) -> Option<Vec<Line>> {
        if !(1..=4).contains(&lines.get_ref().len()) {
            self.mistake(lines.span(), key, "expected 1 to 4 lines".into());
            return None;
        }
        let zone_key = format!("{key}.timezone");
        let lines = lines.into_inner().into_iter().enumerate();
        let lines = lines.map(|(n, line)| {
            // Without a size, that of the built-in line at its place, or of the last one.
            let size = built_in[n.min(built_in.len() - 1)].font.size;
            Line {
                format: line.format.0,
                fit: line.font.size.is_none(),
                font: line.font.or_points(size),
                zone: self.zone(&zone_key, line.timezone, common),
            }
        });
        Some(lines.collect())
    }

    /// The zone that `name` asks for: `""` or no key the `inherited` one, `"local"` the system's,
    /// which is `None`, and else a zone of the tz database.
    fn zone(
        &self,
        key: &str,
        name: Option<Spanned<String>>,
        inherited: &Option<TimeZone>,
    ) -> Option<TimeZone> {
        let Some(name) = name.filter(|name| !name.get_ref().is_empty()) else {
            return inherited.clone();
        };
        if name.get_ref() == "local" {
            return None;
        }
        TimeZone::get(name.get_ref()).ok().or_else(|| {
            let zones: Vec<String> = jiff::tz::db()
                .available()
                .map(|zone| zone.to_string())
                .collect();
            let help = nearest(name.get_ref(), zones.iter().map(String::as_str))
                .map(|meant| Help::Meant(meant.to_owned()));
            let what = format!("unknown time zone {:?}", name.get_ref());
            self.mistake_with(name.span(), key, what, help);
            inherited.clone()
        })
    }

    /// The names of the locale that `name` asks for; `None` for `""` and no key.
    fn locale_names(&self, key: &str, name: Option<Spanned<String>>) -> Option<Box<Names>> {
        let name = name.filter(|name| !name.get_ref().is_empty())?;
        let names = Names::find(name.get_ref());
        if names.is_none() {
            let what = format!("unknown locale {:?}", name.get_ref());
            self.mistake(name.span(), key, what);
        }
        names.map(Box::new)
    }
}

/// What a `command` of the clock says; `None` for a calendar that there is not.
fn clock_click(command: &str) -> Option<ClockClick> {
    Some(match command.trim() {
        "" => ClockClick::Nothing,
        "calendar" => ClockClick::Calendar(Months::One),
        "calendar:3" => ClockClick::Calendar(Months::Three),
        "calendar:12" => ClockClick::Calendar(Months::Twelve),
        other if other.starts_with("calendar:") => return None,
        _ => ClockClick::Run(command.to_owned()),
    })
}
#[cfg(test)]
mod tests {
    use super::MAX_CLOCKS;
    use crate::calendar::Months;
    use crate::config::ClockClick;
    use crate::config::Config;
    use crate::config::error;
    use crate::locale::Names;
    use jiff::tz::TimeZone;

    #[test]
    fn the_clock_opens_the_calendar_unless_told_otherwise() {
        use ClockClick::{Calendar, Nothing, Run};
        use Months::{One, Three, Twelve};
        let clicks = |text: &str| {
            let clock = Config::parse(text).unwrap().clock;
            [clock.command, clock.middle_command, clock.right_command]
        };
        let built_in = [Calendar(One), Calendar(Three), Calendar(Twelve)];
        assert_eq!(clicks(""), built_in);
        let given = "[clock]\ncommand = \"calendar:12\"\nmiddle_command = \"calendar\"\n\
                     right_command = \" calendar:3 \"";
        assert_eq!(
            clicks(given),
            [Calendar(Twelve), Calendar(One), Calendar(Three)]
        );
        let none = "[clock]\ncommand = \"\"\nmiddle_command = \"\"\nright_command = \" \"";
        assert_eq!(clicks(none), [Nothing, Nothing, Nothing]);
        // A command of one's own leaves the other buttons as they are.
        let own = [
            Run("gsimplecal".to_owned()),
            Calendar(Three),
            Calendar(Twelve),
        ];
        assert_eq!(clicks("[clock]\ncommand = \"gsimplecal\""), own);
        assert_eq!(
            clicks("[clock]\nright_command = \"calendar -y\"")[2],
            Run("calendar -y".to_owned())
        );
        for key in ["command", "middle_command", "right_command"] {
            for value in ["calendar:1", "calendar:6", "calendar:", "calendar:year"] {
                let what = error(&format!("[clock]\n{key} = \"{value}\""));
                let expected = format!("error: clock.{key}: expected \"calendar\"");
                assert!(what.contains(&expected), "{value}: {what}");
            }
        }
    }

    #[test]
    fn zones_are_inherited_and_local_is_the_systems() {
        let config = Config::parse(
            "[clock]\ntimezone = \"America/New_York\"\ntooltip_timezone = \"local\"\n\
             lines = [{ format = \"%H\", font = \"a 8\" }, \
             { format = \"%H\", font = \"a 8\", timezone = \"Asia/Tokyo\" }]\n\
             [[calendar.clocks]]\nlabel = \"here\"\ntimezone = \"local\"\n\
             [[calendar.clocks]]\n",
        )
        .unwrap();
        let zone = |name| Some(TimeZone::get(name).unwrap());
        let new_york = zone("America/New_York");
        assert_eq!(config.clock.lines[0].zone, new_york);
        assert_eq!(config.clock.lines[1].zone, zone("Asia/Tokyo"));
        assert_eq!(config.clock.tooltip_zone, None);
        assert_eq!(config.calendar.zone, new_york);
        assert_eq!(config.calendar.clocks[0].zone, None);
        assert_eq!(config.calendar.clocks[1].zone, new_york);
        assert_eq!(config.calendar.clocks[1].format, "%H:%M");

        // Also the built-in lines.
        let config = Config::parse("[clock]\ntimezone = \"Asia/Tokyo\"").unwrap();
        assert!(
            config
                .clock
                .lines
                .iter()
                .all(|l| l.zone == zone("Asia/Tokyo"))
        );
        assert_eq!(config.clock.tooltip_zone, zone("Asia/Tokyo"));
        let config = Config::parse("[calendar]\ntimezone = \"Asia/Tokyo\"").unwrap();
        assert_eq!(config.clock.lines[0].zone, None);
        assert_eq!(config.calendar.zone, zone("Asia/Tokyo"));
    }

    #[test]
    fn the_calendar_takes_the_clocks_locale_unless_it_has_one() {
        let de = Names::find("de_DE").map(Box::new);
        let config = Config::parse("[clock]\nlocale = \"de_DE\"").unwrap();
        assert_eq!(
            (config.clock.names, config.calendar.names),
            (de.clone(), de.clone())
        );
        let config = Config::parse("[calendar]\nlocale = \"de_DE.UTF-8\"").unwrap();
        assert_eq!((config.clock.names, config.calendar.names), (None, de));
    }

    #[test]
    fn unknown_zones_and_locales_name_the_key() {
        for (text, key) in [
            ("[clock]\ntimezone = \"Mars/Base\"", "clock.timezone"),
            (
                "[clock]\ntooltip_timezone = \"x\"",
                "clock.tooltip_timezone",
            ),
            (
                "[clock]\nlines = [{ format = \"%H\", font = \"a 8\", timezone = \"x\" }]",
                "clock.lines.timezone",
            ),
            ("[calendar]\ntimezone = \"x\"", "calendar.timezone"),
            (
                "[[calendar.clocks]]\ntimezone = \"x\"",
                "calendar.clocks.timezone",
            ),
            ("[clock]\nlocale = \"xx_XX\"", "clock.locale"),
            ("[calendar]\nlocale = \"german\"", "calendar.locale"),
            ("[calendar]\nfirst_weekday = \"Montag\"", "first_weekday"),
            ("[calendar]\nweek_numbers = \"jp\"", "week_numbers"),
            ("[calendar]\ndate_format = \"%!\"", "date_format"),
            (
                "[calendar]\ntoday_background = \"nope\"",
                "calendar.today_background",
            ),
        ] {
            let error = error(text);
            assert!(
                error.contains(key) && error.contains("line "),
                "{text}: {error}"
            );
        }
        let many = "[[calendar.clocks]]\n".repeat(MAX_CLOCKS + 1);
        assert!(error(&many).contains("calendar.clocks"));
    }
}
