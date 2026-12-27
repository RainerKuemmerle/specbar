use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use specbar::config::Paint;
use specbar::{Config, check, info, supervise};

fn main() -> ExitCode {
    // Started by a bar to draw a single icon.
    if let Some(status) = specbar::icons::helper::serve() {
        return status;
    }
    let options = match options(std::env::args_os().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("specbar: {message}");
            return ExitCode::from(2);
        }
    };
    let path = match options {
        Options::Bar(path) => path,
        Options::Check(path, warnings_status) => {
            let outcome = check::run(path.as_deref(), warnings_status, Paint::for_stderr());
            eprint!("{}", outcome.findings);
            if outcome.good {
                print(&outcome.verdict);
            } else {
                eprint!("{}", outcome.verdict);
            }
            return ExitCode::from(outcome.status);
        }
        Options::Info(path) => {
            let checked = check::check(path.as_deref());
            let (report, good) = info::report(&checked);
            print(&report);
            return if good {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
        Options::Version => {
            print(concat!("specbar ", env!("CARGO_PKG_VERSION"), "\n"));
            return ExitCode::SUCCESS;
        }
        Options::Help => {
            print(HELP);
            return ExitCode::SUCCESS;
        }
    };
    // What was started supervises; the bar is a child of it. Without that, this one is the bar.
    if !supervise::is_bar()
        && let Some(status) = supervise::run()
    {
        return ExitCode::from(status);
    }
    let config = match Config::load(path.as_deref()) {
        Ok(config) => config,
        Err(report) => {
            let report = report.render(Paint::for_stderr());
            eprintln!("specbar: {}", report.trim_end());
            return ExitCode::FAILURE;
        }
    };
    match specbar::run(config, path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("specbar: {error}");
            ExitCode::FAILURE
        }
    }
}

/// A reader that has gone, such as `head`, is no reason to panic.
fn print(text: &str) {
    let _ = std::io::stdout().write_all(text.as_bytes());
}

enum Options {
    /// Run the bar, with the configuration file if one was named.
    Bar(Option<PathBuf>),
    Info(Option<PathBuf>),
    /// And whether warnings alone have a status of their own.
    Check(Option<PathBuf>, bool),
    Version,
    Help,
}

const HELP: &str = "\
Usage: specbar [-c FILE] [--check [--warnings-status] | --info]

  -c, --config FILE  read this configuration file, which must exist
      --check        only check the configuration, and start no bar
      --warnings-status
                     with --check: the status is 3 for warnings without mistakes
      --info         say what a report of a problem needs, and start no bar
  -V, --version      say the version
  -h, --help         say this

Without options it shows the bar, with ~/.config/specbar/config.toml if there is one.
";

fn options(mut args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let mut path = None;
    let (mut info, mut check, mut warnings_status) = (false, false, false);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-c" | "--config") => {
                let value = args
                    .next()
                    .ok_or_else(|| format!("{} needs a path", arg.to_string_lossy()))?;
                path = Some(value.into());
            }
            Some("--info") => info = true,
            Some("--check") => check = true,
            Some("--warnings-status") => warnings_status = true,
            Some("-V" | "--version") => return Ok(Options::Version),
            Some("-h" | "--help") => return Ok(Options::Help),
            _ => return Err(format!("unexpected argument: {}", arg.to_string_lossy())),
        }
    }
    if warnings_status && !check {
        return Err("--warnings-status is for --check".to_owned());
    }
    Ok(match (check, info) {
        (true, true) => return Err("--check and --info exclude each other".to_owned()),
        (true, false) => Options::Check(path, warnings_status),
        (false, true) => Options::Info(path),
        (false, false) => Options::Bar(path),
    })
}
