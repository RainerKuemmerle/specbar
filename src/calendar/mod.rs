//! The dates of a calendar: months, the grid of a month and week numbers. No drawing.

pub mod view;

use jiff::civil::{Date, Weekday};
use jiff::{Span, Timestamp, tz::TimeZone};

/// The years that can be shown.
pub const FIRST_YEAR: i16 = 1;
pub const LAST_YEAR: i16 = 9999;
/// Weeks of a month's page: the most that a month can touch.
pub const ROWS: usize = 6;

/// How weeks are numbered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Numbering {
    /// ISO 8601: weeks start on Monday, week 1 holds the first Thursday of the year.
    #[default]
    Iso,
    /// Weeks start on Sunday, week 1 holds the 1st of January.
    Us,
    /// As `%U` and `%W`: week 1 is the first whole week of the year, from the calendar's first
    /// weekday, and the days before it are week 0.
    FirstFullWeek,
}

/// How many months a calendar shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Months {
    One,
    /// The month before, the month and the one after.
    Three,
    /// January to December of a year.
    Twelve,
}

impl Months {
    /// How many months the arrows, the wheel and the keys of a month move by.
    pub fn step(self) -> i32 {
        match self {
            Self::One | Self::Three => 1,
            Self::Twelve => 12,
        }
    }

    /// How many months are shown.
    pub fn count(self) -> i32 {
        match self {
            Self::One => 1,
            Self::Three => 3,
            Self::Twelve => 12,
        }
    }

    /// The month to turn from when `month` is asked for: of three, both neighbours must exist.
    pub fn anchor(self, month: Month) -> Month {
        match self {
            Self::Three if month.plus(-1) == month => month.plus(1),
            Self::Three if month.plus(1) == month => month.plus(-1),
            _ => month,
        }
    }

    /// The months shown for `month`, in order.
    pub fn shown(self, month: Month) -> Vec<Month> {
        let month = self.anchor(month);
        match self {
            Self::One => vec![month],
            Self::Three => (-1..=1).map(|by| month.plus(by)).collect(),
            Self::Twelve => (1..=12).map(|m| Month { month: m, ..month }).collect(),
        }
    }

    /// Whether `month` shows what today's month would.
    pub fn is_current(self, month: Month, today: Month) -> bool {
        match self {
            Self::One => month == today,
            Self::Three => self.anchor(month) == self.anchor(today),
            Self::Twelve => month.year == today.year,
        }
    }
}

/// A month of a year.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Month {
    pub year: i16,
    /// 1 to 12.
    pub month: i8,
}

impl Month {
    pub fn of(date: Date) -> Self {
        Self {
            year: date.year(),
            month: date.month(),
        }
        .plus(0)
    }

    /// `by` months later, stopping at the ends of the years.
    pub fn plus(self, by: i32) -> Self {
        let index = i32::from(self.year) * 12 + i32::from(self.month) - 1;
        let low = i32::from(FIRST_YEAR) * 12;
        let high = i32::from(LAST_YEAR) * 12 + 11;
        let index = index.saturating_add(by).clamp(low, high);
        Self {
            year: (index / 12) as i16,
            month: (index % 12 + 1) as i8,
        }
    }
}

/// How many days `date` is after the last `first`.
fn since(first: Weekday, date: Date) -> i8 {
    date.weekday().since(first)
}

/// The days shown for `month`, row by row, each row starting with `first`. `None` beyond the
/// last date there is.
pub fn grid(month: Month, first: Weekday) -> [Option<Date>; 7 * ROWS] {
    let mut days = [None; 7 * ROWS];
    let Ok(start) = Date::new(month.year, month.month, 1) else {
        return days;
    };
    let lead = i64::from(since(first, start));
    for (n, day) in days.iter_mut().enumerate() {
        *day = start.checked_add(Span::new().days(n as i64 - lead)).ok();
    }
    days
}

/// The number of the week that holds `date`. `first` is the calendar's first weekday, which
/// only [`Numbering::FirstFullWeek`] follows.
pub fn week_of(numbering: Numbering, date: Date, first: Weekday) -> i16 {
    match numbering {
        Numbering::Iso => i16::from(date.iso_week_date().week()),
        Numbering::Us => {
            // The Saturday of its week says which year the week belongs to.
            let left = 6 - i64::from(since(Weekday::Sunday, date));
            match date.checked_add(Span::new().days(left)) {
                Ok(saturday) => (saturday.day_of_year() - 1) / 7 + 1,
                Err(_) => 1,
            }
        }
        Numbering::FirstFullWeek => (date.day_of_year() + 6 - i16::from(since(first, date))) / 7,
    }
}

/// The number to show beside a row: of the week that holds most of its days, which is the one of
/// its middle day.
pub fn row_week(numbering: Numbering, row: &[Option<Date>], first: Weekday) -> Option<i16> {
    let date = row.get(3).copied().flatten();
    let date = date.or_else(|| row.iter().rev().copied().flatten().next())?;
    Some(week_of(numbering, date, first))
}

/// The date at `now` in `zone`.
pub fn today(now: Timestamp, zone: &TimeZone) -> Date {
    now.to_zoned_datetime(zone.clone()).date()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use Numbering::{FirstFullWeek, Iso, Us};
    use Weekday::{Monday, Saturday, Sunday, Wednesday};

    fn week_of_row_with(numbering: Numbering, day: Date, first: Weekday) -> i16 {
        let grid = grid(Month::of(day), first);
        let row = grid.chunks(7).find(|row| row.contains(&Some(day))).unwrap();
        row_week(numbering, row, first).unwrap()
    }

    #[test]
    fn iso_weeks_around_new_year() {
        for (day, week) in [
            (date(2020, 12, 31), 53),
            (date(2021, 1, 1), 53),
            (date(2021, 1, 3), 53),
            (date(2021, 1, 4), 1),
            (date(2024, 12, 29), 52),
            (date(2024, 12, 30), 1),
            (date(2025, 1, 1), 1),
            (date(2026, 1, 1), 1),
            (date(2026, 12, 28), 53),
            (date(2027, 1, 3), 53),
            (date(2027, 1, 4), 1),
            (date(2028, 1, 2), 52),
            (date(2028, 1, 3), 1),
        ] {
            assert_eq!(week_of(Iso, day, Monday), week, "{day}");
        }
    }

    #[test]
    fn years_of_53_weeks() {
        let long: Vec<i16> = (2015..=2040)
            .filter(|year| week_of(Iso, date(*year, 12, 28), Monday) == 53)
            .collect();
        assert_eq!(long, [2015, 2020, 2026, 2032, 2037]);
    }

    #[test]
    fn us_weeks_start_on_sunday_and_hold_new_year_in_week_1() {
        for (day, week) in [
            // 2021 starts on a Friday.
            (date(2020, 12, 26), 52),
            (date(2020, 12, 27), 1),
            (date(2021, 1, 2), 1),
            (date(2021, 1, 3), 2),
            (date(2021, 12, 31), 1),
            // 2023 starts on a Sunday.
            (date(2022, 12, 31), 53),
            (date(2023, 1, 1), 1),
            (date(2023, 1, 8), 2),
        ] {
            assert_eq!(week_of(Us, day, Sunday), week, "{day}");
        }
    }

    #[test]
    fn first_full_weeks_are_those_of_strftime() {
        for year in 2019..=2030 {
            for (first, format) in [(Sunday, "%U"), (Monday, "%W")] {
                let mut day = date(year, 1, 1);
                while day.year() == year {
                    let expected: i16 = jiff::fmt::strtime::format(format, day)
                        .unwrap()
                        .parse()
                        .unwrap();
                    assert_eq!(
                        week_of(FirstFullWeek, day, first),
                        expected,
                        "{day} {format}"
                    );
                    day = day.tomorrow().unwrap();
                }
            }
        }
    }

    #[test]
    fn a_row_has_the_week_of_most_of_its_days() {
        // Monday to Saturday of ISO week 2 in a row that starts on Sunday.
        assert_eq!(week_of_row_with(Iso, date(2026, 1, 4), Sunday), 2);
        assert_eq!(week_of_row_with(Iso, date(2026, 1, 4), Monday), 1);
        // A row from Saturday: six of its days are of the week after.
        assert_eq!(week_of_row_with(Iso, date(2026, 1, 3), Saturday), 2);
        // US weeks in rows from Monday: Monday to Saturday are of the week of the row.
        assert_eq!(week_of_row_with(Us, date(2021, 1, 3), Monday), 1);
        assert_eq!(week_of_row_with(Us, date(2021, 1, 4), Monday), 2);
        assert_eq!(week_of_row_with(Iso, date(2026, 6, 10), Wednesday), 24);
    }

    #[test]
    fn a_page_has_six_weeks_from_the_first_weekday() {
        let march = Month {
            year: 2026,
            month: 3,
        };
        // The 1st is a Sunday.
        let monday = grid(march, Monday);
        assert_eq!(monday[0], Some(date(2026, 2, 23)));
        assert_eq!(monday[6], Some(date(2026, 3, 1)));
        assert_eq!(monday[41], Some(date(2026, 4, 5)));
        assert_eq!(grid(march, Sunday)[0], Some(date(2026, 3, 1)));
        assert_eq!(grid(march, Saturday)[0], Some(date(2026, 2, 28)));
    }

    #[test]
    fn leap_years() {
        for (year, leap) in [(2024, true), (2025, false), (1900, false), (2000, true)] {
            let days = grid(Month { year, month: 2 }, Monday)
                .iter()
                .flatten()
                .filter(|d| d.year() == year && d.month() == 2)
                .count();
            assert_eq!(days, if leap { 29 } else { 28 }, "{year}");
        }
    }

    #[test]
    fn months_stop_at_the_ends_of_the_years() {
        let first = Month { year: 1, month: 1 };
        let last = Month {
            year: 9999,
            month: 12,
        };
        assert_eq!(first.plus(-1), first);
        assert_eq!(first.plus(i32::MIN), first);
        assert_eq!(last.plus(1), last);
        assert_eq!(last.plus(i32::MAX), last);
        assert_eq!(first.plus(12), Month { year: 2, month: 1 });
        assert_eq!(
            Month {
                year: 2026,
                month: 1
            }
            .plus(-1)
            .month,
            12
        );
        for weekday in [Monday, Sunday, Saturday] {
            for month in [first, last] {
                let grid = grid(month, weekday);
                for numbering in [Iso, Us, FirstFullWeek] {
                    for row in grid.chunks(7) {
                        row_week(numbering, row, weekday);
                    }
                }
                assert!(grid.iter().flatten().count() >= 31);
            }
        }
        // Before the first year there are still dates; after the last, none.
        assert_eq!(grid(first, Sunday)[0], Some(date(0, 12, 31)));
        assert_eq!(grid(last, Monday)[41], None);
    }

    #[test]
    fn the_months_of_each_view() {
        let month = |year, month| Month { year, month };
        let now = month(2026, 12);
        assert_eq!(Months::One.shown(now), [now]);
        let three = [month(2026, 11), now, month(2027, 1)];
        assert_eq!(Months::Three.shown(now), three);
        let year = Months::Twelve.shown(now);
        assert_eq!(year.len(), 12);
        assert_eq!((year[0], year[11]), (month(2026, 1), now));
        // At the ends of the years there are three months all the same.
        let first = [month(1, 1), month(1, 2), month(1, 3)];
        assert_eq!(Months::Three.shown(month(1, 1)), first);
        let last = [month(9999, 10), month(9999, 11), month(9999, 12)];
        assert_eq!(Months::Three.shown(month(9999, 12)), last);
        assert_eq!(Months::Twelve.shown(month(9999, 12))[0], month(9999, 1));

        assert!(Months::Twelve.is_current(month(2026, 1), now));
        assert!(!Months::Twelve.is_current(month(2027, 12), now));
        assert!(Months::Three.is_current(now, now));
        assert!(!Months::Three.is_current(month(2026, 11), now));
        assert!(Months::Three.is_current(month(1, 2), month(1, 1)));
        assert_eq!([Months::One.step(), Months::Twelve.step()], [1, 12]);
    }

    #[test]
    fn today_depends_on_the_zone() {
        let zone = |name| TimeZone::get(name).unwrap();
        let now: Timestamp = "2026-12-31T23:30:00Z".parse().unwrap();
        assert_eq!(today(now, &zone("Europe/Berlin")), date(2027, 1, 1));
        assert_eq!(today(now, &zone("America/New_York")), date(2026, 12, 31));
        assert_eq!(today(now, &zone("Pacific/Kiritimati")), date(2027, 1, 1));
        assert_eq!(today(now, &zone("Pacific/Niue")), date(2026, 12, 31));
    }

    #[test]
    fn a_day_changes_also_where_midnight_is_skipped() {
        // Daylight saving begins at midnight: from 23:59:59 straight to 01:00.
        for (name, before, day) in [
            ("America/Havana", "2026-03-08T04:59:59Z", date(2026, 3, 7)),
            ("America/Santiago", "2026-09-06T03:59:59Z", date(2026, 9, 5)),
            ("Asia/Beirut", "2026-03-28T21:59:59Z", date(2026, 3, 28)),
        ] {
            let zone = TimeZone::get(name).unwrap();
            let before: Timestamp = before.parse().unwrap();
            assert_eq!(today(before, &zone), day, "{name}");
            let after = Timestamp::from_second(before.as_second() + 1).unwrap();
            assert_eq!(today(after, &zone), day.tomorrow().unwrap(), "{name}");
            assert_eq!(after.to_zoned_datetime(zone).hour(), 1, "{name}");
            // Where the bar's clock ticks anyway.
            assert_eq!(after.as_second() % 60, 0);
        }
    }
}
