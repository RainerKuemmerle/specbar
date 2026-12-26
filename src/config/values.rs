//! The values of the file that are checked as they are read: fonts, glyphs, time formats,
//! numbers within bounds, and the words for days.

use jiff::civil::Weekday;
use serde::Deserialize;
use serde::de::{Deserializer, Error as _};

use super::Font;
use crate::asb::Asb;
use crate::calendar::Numbering;
use crate::theme::ColorRef;

/// A font as the file gives it. Without a size it takes that of its place, which on the bar
/// follows `panel.size`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FontSpec {
    pub(super) family: String,
    pub(super) size: Option<f32>,
}

impl FontSpec {
    /// Parses `"Family Name"` or `"Family Name 8"`: a last word that is a number is the size.
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let invalid = || {
            format!(
                "invalid font {text:?}: expected \"Family Name\" or \"Family Name SIZE\", \
                 SIZE from 1 to 200"
            )
        };
        let text = text.trim();
        let (family, last) = text.rsplit_once(' ').unwrap_or(("", text));
        let (family, size) = match last.parse::<f32>() {
            Ok(size) if (1.0..=200.0).contains(&size) => (family.trim(), Some(size)),
            Ok(_) => return Err(invalid()),
            Err(_) => (text, None),
        };
        if family.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            family: family.to_owned(),
            size,
        })
    }

    /// Puts what it says into `font`.
    pub(super) fn set(self, font: &mut Font) {
        font.family = self.family;
        font.size = self.size.unwrap_or(font.size);
    }

    pub(super) fn or_points(self, points: f32) -> Font {
        Font {
            family: self.family,
            size: self.size.unwrap_or(points),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Day {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl From<Day> for Weekday {
    fn from(day: Day) -> Self {
        match day {
            Day::Monday => Self::Monday,
            Day::Tuesday => Self::Tuesday,
            Day::Wednesday => Self::Wednesday,
            Day::Thursday => Self::Thursday,
            Day::Friday => Self::Friday,
            Day::Saturday => Self::Saturday,
            Day::Sunday => Self::Sunday,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum FirstWeekday {
    Auto,
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl From<FirstWeekday> for Option<Weekday> {
    fn from(day: FirstWeekday) -> Self {
        Some(match day {
            FirstWeekday::Auto => return None,
            FirstWeekday::Monday => Weekday::Monday,
            FirstWeekday::Tuesday => Weekday::Tuesday,
            FirstWeekday::Wednesday => Weekday::Wednesday,
            FirstWeekday::Thursday => Weekday::Thursday,
            FirstWeekday::Friday => Weekday::Friday,
            FirstWeekday::Saturday => Weekday::Saturday,
            FirstWeekday::Sunday => Weekday::Sunday,
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum WeekNumbers {
    Off,
    Iso,
    Us,
    FirstFullWeek,
}

impl From<WeekNumbers> for Option<Numbering> {
    fn from(numbers: WeekNumbers) -> Self {
        match numbers {
            WeekNumbers::Off => None,
            WeekNumbers::Iso => Some(Numbering::Iso),
            WeekNumbers::Us => Some(Numbering::Us),
            WeekNumbers::FirstFullWeek => Some(Numbering::FirstFullWeek),
        }
    }
}

/// An integer within `MIN..=MAX`.
#[derive(Clone, Copy)]
pub(super) struct Bounded<const MIN: u32, const MAX: u32>(pub(super) u32);

impl<'de, const MIN: u32, const MAX: u32> Deserialize<'de> for Bounded<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = i64::deserialize(deserializer)?;
        u32::try_from(value)
            .ok()
            .filter(|v| (MIN..=MAX).contains(v))
            .map(Self)
            .ok_or_else(|| D::Error::custom(format!("{value} is not within {MIN} to {MAX}")))
    }
}

impl<'de> Deserialize<'de> for ColorRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl<'de> Deserialize<'de> for FontSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl<'de> Deserialize<'de> for Asb {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let [alpha, saturation, brightness] = <[i64; 3]>::deserialize(deserializer)?;
        let within = |value: i64, low: i64| {
            if (low..=100).contains(&value) {
                Ok(value)
            } else {
                Err(D::Error::custom(format!(
                    "{value} is not within {low} to 100"
                )))
            }
        };
        Ok(Self::new(
            within(alpha, 0)? as u8,
            within(saturation, -100)? as i8,
            within(brightness, -100)? as i8,
        ))
    }
}

/// A character or a few, drawn as an icon.
pub(super) struct Glyph(pub(super) String);

impl<'de> Deserialize<'de> for Glyph {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let glyph = String::deserialize(deserializer)?;
        if glyph.chars().count() > 8 || glyph.chars().any(char::is_control) {
            return Err(D::Error::custom(format!(
                "invalid glyph {glyph:?}: expected at most 8 characters"
            )));
        }
        Ok(Self(glyph))
    }
}

/// A `strftime` format that can format a time.
pub(super) struct Format(pub(super) String);

impl<'de> Deserialize<'de> for Format {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let format = String::deserialize(deserializer)?;
        let sample = jiff::Timestamp::UNIX_EPOCH.to_zoned_datetime(jiff::tz::TimeZone::UTC);
        jiff::fmt::strtime::format(&format, &sample)
            .map_err(|e| D::Error::custom(format!("invalid time format {format:?}: {e}")))?;
        Ok(Self(format))
    }
}

#[cfg(test)]
mod tests {
    use crate::config::error;
    use crate::config::{ButtonFace, Config, Font};

    #[test]
    fn a_font_without_a_size_takes_that_of_its_place() {
        let font = |family: &str, size| Font {
            family: family.to_owned(),
            size,
        };
        let file = "[panel]\nsize = 84\n\
                    [battery]\nfont = \"Ubuntu Mono\"\n\
                    [volume]\nfont = \" Symbols Nerd Font Mono \"\n\
                    [menu]\nfont = \"Liberation Sans\"\n\
                    [calendar]\nheader_font = \"Sans\"\n\
                    [button.b]\nglyph = \"g\"\nfont = \"Sans\"\ncommand = \"c\"\n\
                    [script.s]\nexec = \"c\"\nfont = \"Sans\"\n\
                    [clock]\nlines = [{ format = \"%d\", font = \"Sans\" }, \
                    { format = \"%H\", font = \"IBM 3270 12\" }, \
                    { format = \"%M\", font = \"Sans\" }]\n";
        let config = Config::parse(file).unwrap();
        assert_eq!(config.battery.font, font("Ubuntu Mono", 30.0));
        assert_eq!(config.volume.font, font("Symbols Nerd Font Mono", 40.0));
        assert_eq!(config.volume.panel_points, 16.0);
        // A popup's stays.
        assert_eq!(config.menu.font, font("Liberation Sans", 10.0));
        assert_eq!(config.calendar.header_font, font("Sans", 10.0));
        let ButtonFace::Glyph { font: button, .. } = &config.buttons["b"].face else {
            panic!("a glyph");
        };
        assert_eq!(*button, font("Sans", 40.0));
        assert_eq!(config.scripts["s"].font, font("Sans", 18.0));
        let lines: Vec<_> = config
            .clock
            .lines
            .iter()
            .map(|l| (&l.font, l.fit))
            .collect();
        assert_eq!(
            lines,
            [
                (&font("Sans", 16.0), true),
                (&font("IBM 3270", 12.0), false),
                // As the built-in line there is none of: the last one's.
                (&font("Sans", 18.0), true),
            ]
        );
        for bad in ["", "12", "Sans 0", "Sans 201", "IBM 3270", "Sans -1"] {
            let what = error(&format!("[battery]\nfont = \"{bad}\""));
            assert!(what.contains("invalid font"), "{bad:?}: {what}");
        }
    }
}
