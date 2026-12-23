//! The time shown: its zone, its formatting and when it next changes.

use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::config::Line;

/// Where the zone comes from.
#[derive(Debug)]
pub enum Zone {
    /// `TZ` is set, which cannot change while the bar runs.
    Environment,
    /// A TZif file, normally `/etc/localtime`, which may be replaced at any time.
    File(PathBuf),
}

const LOCALTIME: &str = "/etc/localtime";

impl Zone {
    /// `TZ` wins over the file. `SPECBAR_ZONE_FILE` stands in for `/etc/localtime` in tests.
    pub fn from_env() -> Self {
        if let Some(path) = std::env::var_os("SPECBAR_ZONE_FILE") {
            return Self::File(path.into());
        }
        match std::env::var_os("TZ") {
            Some(tz) if !tz.is_empty() => Self::Environment,
            _ => Self::File(LOCALTIME.into()),
        }
    }

    /// The file to watch for changes.
    pub fn file(&self) -> Option<&Path> {
        match self {
            Self::Environment => None,
            Self::File(path) => Some(path),
        }
    }

    /// Reads the zone. UTC if it cannot be read, as the C library does.
    pub fn load(&self) -> TimeZone {
        let zone = match self {
            Self::Environment => TimeZone::try_system().map_err(|e| e.to_string()),
            Self::File(path) => std::fs::read(path)
                .map_err(|e| e.to_string())
                .and_then(|data| TimeZone::tzif("Local", &data).map_err(|e| e.to_string())),
        };
        zone.unwrap_or_else(|e| {
            eprintln!("specbar: cannot read the time zone, using UTC: {e}");
            TimeZone::UTC
        })
    }
}

/// `format` at `now`.
pub fn format(format: &str, now: Timestamp, zone: &TimeZone) -> String {
    // The formats are checked when the configuration is read.
    jiff::fmt::strtime::format(format, &now.to_zoned_datetime(zone.clone())).unwrap_or_default()
}

/// The text of each line at `now`.
pub fn lines(lines: &[Line], now: Timestamp, zone: &TimeZone) -> Vec<String> {
    lines
        .iter()
        .map(|line| format(&line.format, now, zone))
        .collect()
}

/// How often the text can change, in seconds: every second if a format shows them, else every
/// minute.
pub fn step(formats: &[Line]) -> i64 {
    let at = |second| lines(formats, Timestamp::constant(second, 0), &TimeZone::UTC);
    if at(0) == at(1) { 60 } else { 1 }
}

/// The next multiple of `step` after `seconds` since the epoch. Zone offsets are whole minutes,
/// so minute boundaries are the same in every zone.
pub fn next_tick(seconds: i64, step: i64) -> i64 {
    seconds.div_euclid(step) * step + step
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::config::Config;

    /// A version 2 TZif file of a zone with a constant offset.
    pub(crate) fn tzif(offset_hours: i32) -> Vec<u8> {
        let mut data = Vec::new();
        for _ in 0..2 {
            data.extend_from_slice(b"TZif2");
            data.extend_from_slice(&[0; 15]);
            // isutcnt, isstdcnt, leapcnt, timecnt, typecnt, charcnt
            for count in [0u32, 0, 0, 0, 1, 4] {
                data.extend_from_slice(&count.to_be_bytes());
            }
            data.extend_from_slice(&(offset_hours * 3600).to_be_bytes());
            data.extend_from_slice(&[0, 0]);
            data.extend_from_slice(b"TST\0");
        }
        data.extend_from_slice(format!("\nTST{}\n", -offset_hours).as_bytes());
        data
    }

    #[test]
    fn ticks_fall_on_the_boundary() {
        assert_eq!(next_tick(0, 60), 60);
        assert_eq!(next_tick(59, 60), 60);
        assert_eq!(next_tick(60, 60), 120);
        assert_eq!(next_tick(-1, 60), 0);
        assert_eq!(next_tick(59, 1), 60);
    }

    #[test]
    fn only_formats_with_seconds_tick_every_second() {
        let mut lines = Config::default().clock.lines;
        assert_eq!(step(&lines), 60);
        for format in ["%S", "%T", "%s"] {
            lines[0].format = format.to_owned();
            assert_eq!(step(&lines), 1, "{format}");
        }
    }

    #[test]
    fn the_default_lines_follow_the_zone_file() {
        let dir = std::env::temp_dir().join(format!("specbar-zone-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let zone = Zone::File(dir.join("localtime"));
        let config = Config::default();
        let now: Timestamp = "2026-12-23T23:42:59Z".parse().unwrap();
        let show = || lines(&config.clock.lines, now, &zone.load());

        // missing and broken files fall back to UTC
        assert_eq!(show(), ["23 Dec", "23:42"]);
        std::fs::write(dir.join("localtime"), b"rubbish").unwrap();
        assert_eq!(show(), ["23 Dec", "23:42"]);
        std::fs::write(dir.join("localtime"), tzif(2)).unwrap();
        assert_eq!(show(), ["24 Dec", "01:42"]);
        std::fs::write(dir.join("localtime"), tzif(-5)).unwrap();
        assert_eq!(show(), ["23 Dec", "18:42"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
