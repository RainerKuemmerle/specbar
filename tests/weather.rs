//! `examples/scripts/weather.sh` with a made-up `curl` first in `PATH`, a made-up clock and a
//! cache of its own: the real service is never asked. It needs `jq`, and says so if there is none.
//!
//! `data/open-meteo-greenwich.json` is an answer of the service for 51.48, 0.00, recorded once.
//! Weather data by Open-Meteo.com (https://open-meteo.com/), CC BY 4.0.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use specbar::script::Output;

#[path = "common/words.rs"]
mod words;
use specbar::script::panel::Cell;

const RECORDED: &str = include_str!("data/open-meteo-greenwich.json");
/// 2026-12-25 02:20 UTC, five minutes after the recorded answer.
const NOW: u64 = 1_798_165_200;
const MINUTE: u64 = 60;
const HOUR: u64 = 3600;

/// What the script runs besides `curl` and `jq`.
const TOOLS: [&str; 9] = [
    "sh", "awk", "date", "mkdir", "head", "wc", "mv", "rm", "flock",
];

const CURL: &str = r#"#!/bin/sh
echo "$*" >>"$FAKE/requests"
[ ! -e "$FAKE/slow" ] || sleep 1
cat "$FAKE/body"
cat "$FAKE/status" >&2
exit "$(cat "$FAKE/rc")"
"#;

fn which(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
}

/// A home, a cache and a `PATH` of one test's own.
struct Rig {
    dir: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Rig {
    fn new(name: &str) -> Option<Self> {
        if which("jq").is_none() {
            eprintln!("SKIPPED: no jq, the weather script is not tested");
            return None;
        }
        let dir =
            std::env::temp_dir().join(format!("specbar-weather-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let bin = dir.join("bin");
        fs::create_dir_all(&bin).unwrap();
        for tool in TOOLS.iter().chain(&["jq", "cat", "sleep", "grep"]) {
            let path = which(tool).unwrap_or_else(|| panic!("no {tool}"));
            symlink(path, bin.join(tool)).unwrap();
        }
        fs::write(bin.join("curl"), CURL).unwrap();
        fs::set_permissions(bin.join("curl"), fs::Permissions::from_mode(0o755)).unwrap();
        let rig = Self { dir };
        rig.answer(RECORDED, 200);
        Some(rig)
    }

    /// What the next requests get.
    fn answer(&self, body: &str, status: u32) {
        fs::write(self.dir.join("body"), body).unwrap();
        fs::write(self.dir.join("status"), status.to_string()).unwrap();
        fs::write(self.dir.join("rc"), "0").unwrap();
    }

    /// `curl` ends with `rc` from now on.
    fn fail(&self, rc: u32) {
        self.answer("", 0);
        fs::write(self.dir.join("rc"), rc.to_string()).unwrap();
    }

    fn command(&self, now: u64, args: &[&str], env: &[(&str, &str)]) -> Command {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scripts/weather.sh");
        let mut command = Command::new(self.dir.join("bin/sh"));
        command
            .arg(script)
            .args(args)
            .env_clear()
            .env("PATH", self.dir.join("bin"))
            .env("HOME", &self.dir)
            .env("XDG_CACHE_HOME", self.dir.join("cache"))
            .env("FAKE", &self.dir)
            .env("WEATHER_NOW", now.to_string())
            .envs(env.iter().copied());
        command
    }

    /// One run, which must end well and say nothing on standard error.
    fn run_with(&self, now: u64, args: &[&str], env: &[(&str, &str)]) -> Output {
        let done = self.command(now, args, env).output().unwrap();
        assert!(done.status.success(), "{done:?}");
        assert!(done.stderr.is_empty(), "{done:?}");
        let printed = String::from_utf8(done.stdout).unwrap();
        assert_eq!(printed.lines().count(), 1, "{printed}");
        Output::of_run(printed.as_bytes())
    }

    fn run(&self, now: u64) -> Output {
        self.run_with(now, &["51.48", "0.00"], &[])
    }

    /// The command lines of the requests so far.
    fn requests(&self) -> Vec<String> {
        let all = fs::read_to_string(self.dir.join("requests")).unwrap_or_default();
        all.lines().map(str::to_owned).collect()
    }

    fn forget(&self) {
        let _ = fs::remove_dir_all(self.dir.join("cache"));
    }
}

fn tooltip(output: &Output) -> &str {
    output.tooltip.as_deref().unwrap_or_default()
}

fn no_weather(output: &Output, why: &str) {
    assert_eq!(output.text, "–");
    assert_eq!(output.classes, ["stale"]);
    assert_eq!(tooltip(output), format!("No weather: {why}."));
}

/// A made-up answer: `current` and `daily` as given.
fn made_up(current: &str, daily: &str) -> String {
    format!(
        r#"{{"utc_offset_seconds":0,"current":{{{current}}},
            "hourly":{{"time":["2026-12-25T02:00"],"precipitation_probability":[40]}},
            "daily":{{{daily}}}}}"#
    )
}

#[test]
fn the_recorded_answer_is_shown() {
    let Some(rig) = Rig::new("recorded") else {
        return;
    };
    let output = rig.run(NOW);
    assert_eq!(output.text, "13°");
    assert_eq!(output.glyph.as_deref(), Some("\u{f0590}"));
    assert!(output.classes.is_empty());
    assert_eq!(
        tooltip(&output),
        "Overcast, 13 °C\nFeels like 11 °C\nWind 16 km/h\nHumidity 83 %\n\
         Chance of rain: 0 % now, up to 0 % today\nSunrise 08:04, sunset 15:55\n\
         Sat: Light rain, 6 to 13 °C, rain 81 %\nSun: Overcast, 5 to 8 °C, rain 31 %\n\
         Mon: Overcast, 8 to 11 °C, rain 1 %\nWeather data by Open-Meteo.com (CC BY 4.0)"
    );
}

#[test]
fn nothing_is_sent_without_coordinates() {
    let Some(rig) = Rig::new("coordinates") else {
        return;
    };
    let bad: [&[&str]; 8] = [
        &[],
        &["51.48"],
        &["", ""],
        &["91", "0"],
        &["0", "-181"],
        &["51,48", "0"],
        &["51.48\n1", "0"],
        &["$(touch pwned)", "0"],
    ];
    for args in bad {
        let output = rig.run_with(NOW, args, &[]);
        assert_eq!(output.text, "?", "{args:?}");
        assert!(tooltip(&output).contains("Nothing has been sent"));
    }
    assert!(rig.requests().is_empty());
}

#[test]
fn only_rounded_coordinates_and_units_are_sent() {
    let Some(rig) = Rig::new("sent") else {
        return;
    };
    rig.run_with(NOW, &["51.476852", "-0.000123"], &[]);
    let sent = rig.requests().remove(0);
    assert!(sent.contains("?latitude=51.48&longitude=0.00&"), "{sent}");
    assert!(sent.contains("temperature_unit=celsius&wind_speed_unit=kmh&timezone=auto"));
    assert!(sent.starts_with("-q "), "a .curlrc is read: {sent}");

    let env = [("TEMPERATURE", "F"), ("WIND", "mph")];
    let output = rig.run_with(NOW, &["51.48", "0"], &env);
    let sent = rig.requests().remove(1);
    assert!(sent.contains("temperature_unit=fahrenheit&wind_speed_unit=mph"));
    assert!(tooltip(&output).contains("Overcast, 13 °F\n"));
    assert!(tooltip(&output).contains("Wind 16 mph\n"));
    let output = rig.run_with(NOW, &["51.48", "0"], &[("WIND", "ms")]);
    assert!(tooltip(&output).contains("Wind 16 m/s\n"));

    for (key, value) in [("TEMPERATURE", "K"), ("WIND", "kn"), ("SYMBOLS", "x")] {
        let output = rig.run_with(NOW, &["51.48", "0"], &[(key, value)]);
        assert!(tooltip(&output).contains(key), "{output:?}");
    }
    assert_eq!(rig.requests().len(), 3);
}

#[test]
fn each_code_has_its_symbol_and_words_by_day_and_night() {
    let Some(rig) = Rig::new("codes") else {
        return;
    };
    let table = [
        (0, 1, "Clear sky", "\u{f0599}", "\u{2600}"),
        (0, 0, "Clear sky", "\u{f0594}", "\u{263e}"),
        (1, 0, "Mostly clear", "\u{f0594}", "\u{263e}"),
        (2, 1, "Partly cloudy", "\u{f0595}", "\u{26c5}"),
        (2, 0, "Partly cloudy", "\u{f0f31}", "\u{263e}\u{2601}"),
        (3, 1, "Overcast", "\u{f0590}", "\u{2601}"),
        (45, 1, "Fog", "\u{f0591}", "\u{1f32b}"),
        (55, 1, "Heavy drizzle", "\u{f0597}", "\u{1f326}"),
        (65, 1, "Heavy rain", "\u{f0596}", "\u{1f327}"),
        (81, 0, "Rain showers", "\u{f0596}", "\u{1f327}"),
        (75, 1, "Heavy snow", "\u{f0598}", "\u{2744}"),
        (86, 1, "Heavy snow showers", "\u{f0598}", "\u{2744}"),
        (95, 1, "Thunderstorm", "\u{f0593}", "\u{26c8}"),
        (
            99,
            1,
            "Thunderstorm with heavy hail",
            "\u{f0593}",
            "\u{26c8}",
        ),
        (12, 1, "Weather code 12", "\u{f0590}", "\u{2601}"),
    ];
    for (code, day, words, nerd, unicode) in table {
        rig.forget();
        let current = format!(r#""temperature_2m":-0.4,"weather_code":{code},"is_day":{day}"#);
        rig.answer(&made_up(&current, ""), 200);
        let output = rig.run(NOW);
        assert_eq!(output.text, "0°", "{code}");
        assert_eq!(output.glyph.as_deref(), Some(nerd), "{code}");
        assert!(tooltip(&output).starts_with(&format!("{words}, 0 °C\n")));
        let env = [("SYMBOLS", "unicode")];
        let output = rig.run_with(NOW, &["51.48", "0.00"], &env);
        assert_eq!(output.glyph.as_deref(), Some(unicode), "{code}");
    }
}

#[test]
fn values_that_are_missing_or_odd_are_left_out() {
    let Some(rig) = Rig::new("missing") else {
        return;
    };
    let current = r#""temperature_2m":-12.6,"weather_code":3.0,"is_day":1,
        "apparent_temperature":null,"relative_humidity_2m":"$(touch pwned)","wind_speed_10m":1e999"#;
    let daily = r#""time":["2026-12-25","2026-12-26","soon\n",5,"2026-13-45"],
        "weather_code":[null,"rain"],"temperature_2m_max":[1,2],"temperature_2m_min":"cold",
        "sunrise":["$(reboot)"],"sunset":["2026-12-25T15:55\n"]"#;
    rig.answer(&made_up(current, daily), 200);
    let output = rig.run(NOW);
    assert_eq!(output.text, "-13°");
    assert_eq!(
        tooltip(&output),
        "Overcast, -13 °C\nChance of rain: 40 % now\n\
         Weather data by Open-Meteo.com (CC BY 4.0)"
    );
}

#[test]
fn an_unusable_answer_is_a_failed_request() {
    let Some(rig) = Rig::new("unusable") else {
        return;
    };
    let truncated = &RECORDED[..RECORDED.len() / 2];
    let huge = format!("{RECORDED}{}", " ".repeat(70_000));
    let endless = "[".repeat(60_000);
    let twice = format!("{RECORDED}{RECORDED}");
    let cold = made_up(r#""temperature_2m":-999,"weather_code":3"#, "");
    let coded = made_up(r#""temperature_2m":1,"weather_code":100"#, "");
    let bodies = [
        "",
        "null",
        "[]",
        "\"x\"",
        "<html>captive portal</html>",
        truncated,
        &huge,
        &endless,
        &twice,
        &cold,
        &coded,
    ];
    for body in bodies {
        rig.forget();
        rig.answer(body, 200);
        let start = body.get(..40).unwrap_or(body);
        eprintln!("{start:?}");
        no_weather(&rig.run(NOW), "the request failed");
    }
    // What was good before stays.
    rig.forget();
    rig.answer(RECORDED, 200);
    rig.run(NOW);
    rig.answer(truncated, 200);
    let output = rig.run(NOW + 20 * MINUTE);
    assert_eq!(rig.requests().len(), bodies.len() + 2);
    assert_eq!(output.text, "13°");
}

#[test]
fn the_service_may_refuse_or_be_out_of_reach() {
    let Some(rig) = Rig::new("refused") else {
        return;
    };
    rig.answer(r#"{"error":true,"reason":"no"}"#, 400);
    no_weather(&rig.run(NOW), "the weather service refused the request");
    for (status, rc) in [(429, 0), (503, 0), (200, 28), (200, 23)] {
        rig.forget();
        rig.answer(RECORDED, status);
        fs::write(rig.dir.join("rc"), rc.to_string()).unwrap();
        no_weather(&rig.run(NOW), "the request failed");
    }
    rig.forget();
    rig.fail(6);
    no_weather(&rig.run(NOW), "the weather service cannot be reached");
}

#[test]
fn an_hour_of_runs_asks_four_times_whatever_comes_back() {
    let Some(rig) = Rig::new("rate") else {
        return;
    };
    for (i, (body, status, rc)) in [(RECORDED, 200, 0), ("", 500, 0), ("", 400, 0), ("", 0, 28)]
        .into_iter()
        .enumerate()
    {
        rig.forget();
        rig.answer(body, status);
        fs::write(rig.dir.join("rc"), rc.to_string()).unwrap();
        // Each run is a process of its own, as after a restart of the bar.
        for minute in 0..60 {
            rig.run(NOW + minute * MINUTE);
        }
        assert_eq!(rig.requests().len(), 4 * (i + 1), "{status} {rc}");
    }
}

#[test]
fn an_attempt_that_reached_nobody_is_repeated_sooner() {
    let Some(rig) = Rig::new("offline") else {
        return;
    };
    rig.fail(7);
    rig.run(NOW);
    rig.run(NOW + MINUTE);
    assert_eq!(rig.requests().len(), 1);
    rig.answer(RECORDED, 200);
    assert_eq!(rig.run(NOW + 2 * MINUTE).text, "13°");
    assert_eq!(rig.requests().len(), 2);
}

#[test]
fn old_weather_is_marked_and_then_goes() {
    let Some(rig) = Rig::new("old") else {
        return;
    };
    rig.run(NOW);
    rig.fail(6);
    let fresh = rig.run(NOW + 30 * MINUTE);
    assert!(fresh.classes.is_empty());
    // As after a night of suspend, up to three hours.
    let old = rig.run(NOW + 45 * MINUTE);
    assert_eq!(
        (old.text.as_str(), &old.classes[..]),
        ("13°", &["stale".to_owned()][..])
    );
    assert!(tooltip(&old).contains("\nNot updated for 45 minutes\n"));
    // No chance of rain is known here for the next hour, so none is given for "now".
    assert!(tooltip(&old).contains("Chance of rain: up to 0 % today"));
    assert_eq!(rig.run(NOW + 3 * HOUR).text, "13°");
    no_weather(
        &rig.run(NOW + 3 * HOUR + MINUTE),
        "the weather service cannot be reached",
    );
    no_weather(
        &rig.run(NOW + 30 * HOUR),
        "the weather service cannot be reached",
    );
}

#[test]
fn a_new_day_moves_the_forecast_on() {
    let Some(rig) = Rig::new("day") else {
        return;
    };
    // 23:50, and then 40 minutes later without a network.
    let before = NOW + 21 * HOUR + 30 * MINUTE;
    rig.run(before);
    rig.fail(6);
    let output = rig.run(before + 40 * MINUTE);
    let tooltip = tooltip(&output);
    assert!(
        tooltip.contains("\nSun: ") && !tooltip.contains("\nSat: "),
        "{tooltip}"
    );
    assert!(tooltip.contains("\nMon: "), "{tooltip}");
    assert!(tooltip.contains("up to 81 % today"), "{tooltip}");
}

#[test]
fn a_clock_set_back_asks_once() {
    let Some(rig) = Rig::new("clock") else {
        return;
    };
    rig.run(NOW);
    for minute in 0..10 {
        assert_eq!(rig.run(NOW - 5 * HOUR + minute * MINUTE).text, "13°");
    }
    assert_eq!(rig.requests().len(), 2);
}

#[test]
fn a_damaged_cache_does_no_harm() {
    let Some(rig) = Rig::new("damaged") else {
        return;
    };
    rig.run(NOW);
    let file = |kind: &str| {
        let name = format!("cache/specbar/weather-51.48_0.00-celsius-kmh.{kind}");
        rig.dir.join(name)
    };
    for (record, stamp) in [
        ("{", "x[$(touch pwned)] ok"),
        ("[]", "099 ok"),
        ("", "99999999999999999999 ok"),
    ] {
        fs::write(file("json"), record).unwrap();
        fs::write(file("tried"), stamp).unwrap();
        assert_eq!(rig.run(NOW).text, "13°", "{record} {stamp}");
    }
    assert!(!rig.dir.join("pwned").exists());
}

#[test]
fn without_a_cache_nothing_is_asked() {
    let Some(rig) = Rig::new("cache") else {
        return;
    };
    // A file where the directory should be.
    fs::write(rig.dir.join("cache"), "").unwrap();
    let output = rig.run(NOW);
    assert!(tooltip(&output).contains("cache directory"), "{output:?}");
    assert!(rig.requests().is_empty());
}

#[test]
fn runs_at_the_same_time_ask_once() {
    let Some(rig) = Rig::new("together") else {
        return;
    };
    fs::write(rig.dir.join("slow"), "").unwrap();
    let running: Vec<_> = (0..4)
        .map(|_| {
            rig.command(NOW, &["51.48", "0.00"], &[])
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    for child in running {
        let done = child.wait_with_output().unwrap();
        assert!(done.status.success());
        // Those that waited show what the one brought.
        assert_eq!(Output::of_run(&done.stdout).text, "13°");
    }
    assert_eq!(rig.requests().len(), 1);
}

#[test]
fn a_missing_program_is_named() {
    let Some(rig) = Rig::new("programs") else {
        return;
    };
    for tool in ["curl", "jq"] {
        let path = rig.dir.join("bin").join(tool);
        let away = rig.dir.join(tool);
        fs::rename(&path, &away).unwrap();
        let output = rig.run(NOW);
        assert_eq!(output.text, "?");
        assert_eq!(
            tooltip(&output),
            format!("weather.sh: {tool} is not installed")
        );
        fs::rename(&away, &path).unwrap();
    }
    assert!(rig.requests().is_empty());
}

/// The texts of the panel's rows, cells joined by `|`, an empty line for a new block.
fn rows(output: &Output) -> Vec<String> {
    let panel = output.panel.as_ref().expect("a panel");
    let row = |row: &Vec<Cell>| {
        let texts: Vec<&str> = row.iter().map(|c| c.text.as_str()).collect();
        texts.join("|")
    };
    panel.rows.iter().map(row).collect()
}

/// Nine hours from 02:00 and six days from the day before, so that some are past.
fn forecast() -> String {
    let hours: Vec<String> = (2..11)
        .map(|h| format!("\"2026-12-25T{h:02}:00\""))
        .collect();
    let list = |f: &dyn Fn(usize) -> String| (0..9).map(f).collect::<Vec<_>>().join(",");
    format!(
        r#"{{"utc_offset_seconds":0,
            "current":{{"temperature_2m":4.4,"apparent_temperature":1,"wind_speed_10m":20,
              "relative_humidity_2m":90,"weather_code":61,"is_day":0}},
            "hourly":{{"time":[{}],"precipitation_probability":[{}],"temperature_2m":[{}],
              "weather_code":[{}],"is_day":[{}]}},
            "daily":{{"time":["2026-12-24","2026-12-25","2026-12-26","2026-12-27","2026-12-28",
                "2026-12-29","2026-12-30"],
              "weather_code":[0,61,3,0,71,95,1],
              "temperature_2m_max":[9,8,7,6,5,4,3],"temperature_2m_min":[1,0,-1,-2,-3,-4,-5],
              "precipitation_probability_max":[1,80,20,0,50,90,2]}}}}"#,
        hours.join(","),
        list(&|i| (i * 10).to_string()),
        list(&|i| format!("{i}.4")),
        list(&|_| "0".to_owned()),
        list(&|i| u8::from(i > 4).to_string()),
    )
}

#[test]
fn the_panel_has_now_the_next_hours_and_the_coming_days() {
    let Some(rig) = Rig::new("panel") else {
        return;
    };
    rig.answer(&forecast(), 200);
    let output = rig.run(NOW);
    let panel = output.panel.as_ref().unwrap();
    assert_eq!(panel.title, "");
    assert_eq!(panel.footer, "Weather data by Open-Meteo.com (CC BY 4.0)");
    assert_eq!(
        rows(&output),
        [
            "4 °C",
            "Light rain",
            "Feels like 1 °C",
            "Wind 20 km/h · Humidity 90 %",
            "",
            // After the hour of now, five of them.
            "03:00|04:00|05:00|06:00|07:00",
            "||||",
            "1°|2°|3°|4°|5°",
            "10 %|20 %|30 %|40 %|50 %",
            "",
            "Today||0°|8°|80 %",
            "Sat||-1°|7°|20 %",
            "Sun||-2°|6°|0 %",
            "Mon||-3°|5°|50 %",
            "Tue||-4°|4°|90 %",
        ]
    );
    // By night and by day.
    let symbols: Vec<_> = panel.rows[6].iter().map(|c| c.glyph.clone()).collect();
    assert_eq!(symbols[0], symbols[3]);
    assert_ne!(symbols[0], symbols[4]);
    assert_eq!(panel.rows[0][0].glyph, output.glyph);
    assert!(panel.rows[0][0].large);

    // The same request serves it, with the hourly values it needs.
    let requests = rig.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].contains(
        "&hourly=precipitation_probability,temperature_2m,weather_code,is_day&forecast_hours=9&"
    ));

    // Old: marked, with fewer hours ahead at three hours.
    rig.fail(7);
    let output = rig.run(NOW + 45 * MINUTE);
    assert_eq!(rows(&output)[0], "Not updated for 45 minutes");
    let age = &output.panel.as_ref().unwrap().rows[0][0];
    assert_eq!(age.class.as_deref(), Some("warning"));
    let output = rig.run(NOW + 3 * HOUR - 5 * MINUTE);
    let hours = &rows(&output)[6];
    assert_eq!(hours, "06:00|07:00|08:00|09:00|10:00");
    // Too old: no weather, and no panel.
    let output = rig.run(NOW + 3 * HOUR + MINUTE);
    assert_eq!(output.text, "–");
    assert_eq!(output.panel, None);
}

#[test]
fn a_record_without_hourly_values_shows_no_hours() {
    let Some(rig) = Rig::new("old-record") else {
        return;
    };
    // As the earlier script kept it: the chance of rain of an hour, and nothing else of it.
    let dir = rig.dir.join("cache/specbar");
    fs::create_dir_all(&dir).unwrap();
    let key = dir.join("weather-51.48_0.00-celsius-kmh");
    let record = format!(
        r#"{{"at":{NOW},"offset":0,"temp":7,"feels":null,"humidity":null,"wind":null,"code":3,
            "day":false,"hours":[{{"t":"2026-12-25T03:00","p":10}}],
            "days":[{{"d":"2026-12-26","code":null,"max":null,"min":null,"p":null}}]}}"#
    );
    // Not `with_extension`: the coordinates have dots.
    let of = |ending: &str| PathBuf::from(format!("{}.{ending}", key.display()));
    fs::write(of("json"), record).unwrap();
    fs::write(of("tried"), format!("{NOW} ok\n")).unwrap();
    let output = rig.run(NOW);
    assert_eq!(rows(&output), ["7 °C", "Overcast", "", "Sat||||"]);
    assert_eq!(rig.requests(), Vec::<String>::new());
}

#[test]
fn hostile_hours_and_days_are_left_out() {
    let Some(rig) = Rig::new("hostile-panel") else {
        return;
    };
    let body = made_up(
        r#""temperature_2m":1,"weather_code":0"#,
        r#""time":["<b>x</b>","2026-12-26"],"weather_code":[3,"$(id)"],
            "temperature_2m_max":["x",1e9]"#,
    )
    .replace(
        r#""precipitation_probability":[40]"#,
        r#""precipitation_probability":[40],"temperature_2m":{"a":1},"weather_code":["`id`"]"#,
    );
    rig.answer(&body, 200);
    let output = rig.run(NOW);
    assert_eq!(
        rows(&output),
        ["1 °C", "Clear sky", "", "Sat||||"],
        "{output:?}"
    );
}

/// One run as a bar tells it, with the clock of the recorded answer.
fn told(rig: &Rig, variables: &[(String, String)]) -> Output {
    let variables: Vec<(&str, &str)> = variables
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    rig.run_with(NOW, &["51.48", "0.00"], &variables)
}

#[test]
fn the_english_is_that_of_the_translation_file() {
    let Some(rig) = Rig::new("handed") else {
        return;
    };
    let alone = rig.run(NOW);
    assert_eq!(told(&rig, &words::english_handed_over()), alone);
    assert_eq!(told(&rig, &words::told("en")), alone);
}

#[test]
fn tooltip_and_panel_speak_the_bars_language() {
    let Some(rig) = Rig::new("german") else {
        return;
    };
    let german = told(&rig, &words::told("de"));
    assert_eq!(
        tooltip(&german),
        "Bedeckt, 13 °C\nGefühlt 11 °C\nWind 16 km/h\nLuftfeuchte 83\u{a0}%\n\
         Regenwahrscheinlichkeit: 0\u{a0}% jetzt, bis zu 0\u{a0}% heute\n\
         Sonnenaufgang 08:04, Sonnenuntergang 15:55\n\
         Sa: Leichter Regen, 6 bis 13 °C, Regen 81\u{a0}%\n\
         So: Bedeckt, 5 bis 8 °C, Regen 31\u{a0}%\n\
         Mo: Bedeckt, 8 bis 11 °C, Regen 1\u{a0}%\nWetterdaten von Open-Meteo.com (CC BY 4.0)"
    );
    let panel = format!("{:?}", german.panel);
    for word in ["Heute", "Gefühlt 11 °C", "Sa", "Wetterdaten"] {
        assert!(panel.contains(word), "{word}: {panel}");
    }
    for language in ["fr", "es", "it", "pt", "nl", "pl"] {
        let output = told(&rig, &words::told(language));
        let all = format!("{} {:?}", tooltip(&output), output.panel);
        assert!(!all.contains("Overcast") && !all.contains("Today"), "{all}");
        assert!(
            !all.contains("{percent}") && !all.contains("{time}"),
            "{all}"
        );
    }
}

#[test]
fn old_weather_and_no_weather_in_polish() {
    let Some(rig) = Rig::new("polish") else {
        return;
    };
    let polish = words::told("pl");
    let variables: Vec<(&str, &str)> = polish
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let at = |now| rig.run_with(now, &["51.48", "0.00"], &variables);
    at(NOW);
    rig.fail(6);
    let old = at(NOW + 32 * MINUTE);
    assert!(
        tooltip(&old).contains("Brak aktualizacji od 32 minut"),
        "{old:?}"
    );
    assert_eq!(
        tooltip(&at(NOW + 30 * HOUR)),
        "Brak danych o pogodzie: usługa pogodowa jest nieosiągalna."
    );
    let usage = rig.run_with(NOW, &[], &variables);
    assert!(tooltip(&usage).contains("Nic nie wysłano"), "{usage:?}");
}
