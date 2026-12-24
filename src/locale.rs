//! The names of months and days of a locale, its first weekday, and a `strftime` format in its
//! words. The data is glibc's, from `pure-rust-locales`, so that no locale has to be installed.

use std::borrow::Cow;
use std::fmt::Write as _;

use jiff::civil::{Date, Weekday};
use pure_rust_locales::{Locale, locale_match};

/// What a locale calls things. Weekdays are from Sunday, as `LC_TIME` has them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names {
    /// Within a date, `%B`.
    pub months: [&'static str; 12],
    /// On their own, as over a calendar; some languages differ.
    pub titles: [&'static str; 12],
    pub month_abbr: [&'static str; 12],
    pub days: [&'static str; 7],
    pub day_abbr: [&'static str; 7],
    pub first_weekday: Weekday,
}

fn table<const N: usize>(names: &[&'static str]) -> Option<[&'static str; N]> {
    <[_; N]>::try_from(names)
        .ok()
        .filter(|names| names.iter().all(|name| !name.is_empty()))
}

fn names(locale: Locale) -> Option<Names> {
    let months = table(locale_match!(locale => LC_TIME::MON))?;
    let titles = locale_match!(locale => LC_TIME::ALT_MON);
    // Weekdays are counted from the date that `week` names, a Sunday or a Monday.
    let origin = locale_match!(locale => LC_TIME::WEEK)
        .and_then(|week| week.get(1).copied())
        .and_then(|date| {
            let part = |v: i64| i8::try_from(v).ok();
            Date::new(
                i16::try_from(date / 10000).ok()?,
                part(date / 100 % 100)?,
                part(date % 100)?,
            )
            .ok()
        })
        .map_or(Weekday::Sunday, Date::weekday);
    let first = locale_match!(locale => LC_TIME::FIRST_WEEKDAY).unwrap_or(1);
    Some(Names {
        months,
        titles: titles.and_then(table).unwrap_or(months),
        month_abbr: table(locale_match!(locale => LC_TIME::ABMON))?,
        days: table(locale_match!(locale => LC_TIME::DAY))?,
        day_abbr: table(locale_match!(locale => LC_TIME::ABDAY))?,
        first_weekday: origin.wrapping_add((first.clamp(1, 7) - 1) as i8),
    })
}

impl Names {
    /// Of the C locale, which is what `strftime` says without one.
    pub fn english() -> Self {
        names(Locale::POSIX).expect("the POSIX locale is complete")
    }

    /// Of a locale such as `de_DE`, `de_DE.UTF-8` or `C`.
    pub fn find(name: &str) -> Option<Self> {
        // Without the character set, which makes no difference here.
        let (base, modifier) = name.split_once('@').unwrap_or((name, ""));
        let base = base.split_once('.').map_or(base, |(base, _)| base);
        if base == "C" || base == "POSIX" {
            return names(Locale::POSIX);
        }
        let with = format!("{base}@{modifier}");
        let locale = Locale::try_from(with.as_str()).or_else(|_| Locale::try_from(base));
        locale.ok().and_then(names)
    }

    /// Of the locale that the environment names for times, as `setlocale` reads it; English if
    /// it names none that is known.
    pub fn from_env(variable: impl Fn(&str) -> Option<String>) -> Self {
        ["LC_ALL", "LC_TIME", "LANG"]
            .iter()
            .find_map(|name| variable(name).filter(|value| !value.is_empty()))
            .and_then(|value| Self::find(&value))
            .unwrap_or_else(Self::english)
    }
}

/// `format` with `%a %A %b %B %h` replaced by the names for `date`, with their flags and width.
/// The rest stays for `strftime`.
pub fn translate<'a>(format: &'a str, names: &Names, date: Date) -> Cow<'a, str> {
    let day = date.weekday().to_sunday_zero_offset() as usize;
    let month = date.month() as usize - 1;
    let mut out = String::new();
    let mut rest = format;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let directive = &rest[at..];
        let flags = directive[1..]
            .find(|c| !matches!(c, '_' | '-' | '^' | '#' | '0'..='9'))
            .map_or(directive.len(), |n| n + 1);
        let Some(conversion) = directive[flags..].chars().next() else {
            rest = directive;
            break;
        };
        let end = flags + conversion.len_utf8();
        let name = match conversion {
            'a' => Some(names.day_abbr[day]),
            'A' => Some(names.days[day]),
            'b' | 'h' => Some(names.month_abbr[month]),
            'B' => Some(names.months[month]),
            _ => None,
        };
        match name {
            Some(name) => {
                let spec = &directive[1..flags];
                let name = if spec.contains('^') {
                    name.to_uppercase()
                } else {
                    name.to_owned()
                };
                let width: usize = spec
                    .trim_start_matches(['_', '-', '^', '#', '0'])
                    .parse()
                    .unwrap_or(0);
                let pad = if spec.starts_with('0') { '0' } else { ' ' };
                for _ in name.chars().count()..width.min(64) {
                    out.push(pad);
                }
                let _ = write!(out, "{}", name.replace('%', "%%"));
            }
            None => out.push_str(&directive[..end]),
        }
        rest = &directive[end..];
    }
    if out.is_empty() && rest.len() == format.len() {
        return Cow::Borrowed(format);
    }
    out.push_str(rest);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn german_names_and_first_weekdays() {
        let de = Names::find("de_DE").unwrap();
        assert_eq!(de.titles[2], "März");
        assert_eq!(de.day_abbr[0], "So");
        assert_eq!(de.first_weekday, Weekday::Monday);
        assert_eq!(Names::find("de_DE.UTF-8").unwrap(), de);
        assert_eq!(Names::find("de_DE.utf8@nothing").unwrap(), de);
        let us = Names::find("en_US").unwrap();
        assert_eq!(us.first_weekday, Weekday::Sunday);
        assert_eq!(Names::find("en_GB").unwrap().first_weekday, Weekday::Monday);
        // Where the name alone differs from the one in a date.
        let ru = Names::find("ru_RU").unwrap();
        assert_ne!(ru.titles, ru.months);
    }

    #[test]
    fn unknown_locales_and_the_environment() {
        for bad in ["", "de", "xx_XX", "German", "de-DE"] {
            assert_eq!(Names::find(bad), None, "{bad:?}");
        }
        assert_eq!(Names::find("C.UTF-8"), Some(Names::english()));
        let env = |pairs: &'static [(&str, &str)]| {
            Names::from_env(move |name| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| (*v).to_owned())
            })
        };
        let de = Names::find("de_DE").unwrap();
        assert_eq!(env(&[("LANG", "de_DE.UTF-8")]), de);
        assert_eq!(env(&[("LANG", "en_US"), ("LC_TIME", "de_DE")]), de);
        assert_eq!(
            env(&[("LC_TIME", "de_DE"), ("LC_ALL", "C")]),
            Names::english()
        );
        assert_eq!(env(&[("LC_ALL", ""), ("LANG", "de_DE")]), de);
        assert_eq!(env(&[("LANG", "tlh_AQ")]), Names::english());
        assert_eq!(env(&[]), Names::english());
    }

    #[test]
    fn only_the_names_of_a_format_are_translated() {
        let de = Names::find("de_DE").unwrap();
        // A Sunday.
        let day = date(2026, 3, 1);
        let t = |format: &str| translate(format, &de, day).into_owned();
        assert_eq!(t("%a %d %b"), "So %d Mär");
        assert_eq!(t("%A, %B %h"), "Sonntag, März Mär");
        assert_eq!(t("%^a|%4a|%-b"), "SO|  So|Mär");
        assert_eq!(t("%%a %H:%M %Y %"), "%%a %H:%M %Y %");
        assert_eq!(t("plain ä %é %"), "plain ä %é %");
        assert!(matches!(translate("%H", &de, day), Cow::Owned(s) if s == "%H"));
    }
}
