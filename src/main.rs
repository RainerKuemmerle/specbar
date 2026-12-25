use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use specbar::{Config, info, supervise};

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
        Options::Info(path) => {
            let config = Config::load(path.as_deref());
            let (report, good) = info::report(path.as_deref(), &config);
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
        Err(message) => {
            eprintln!("specbar: {message}");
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
    Version,
    Help,
}

const HELP: &str = "\
Usage: specbar [-c FILE] [--info]

  -c, --config FILE  read this configuration file, which must exist
      --info         say what a report of a problem needs, and start no bar
  -V, --version      say the version
  -h, --help         say this

Without options it shows the bar, with ~/.config/specbar/config.toml if there is one.
";

fn options(mut args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let mut path = None;
    let mut info = false;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-c" | "--config") => {
                let value = args
                    .next()
                    .ok_or_else(|| format!("{} needs a path", arg.to_string_lossy()))?;
                path = Some(value.into());
            }
            Some("--info") => info = true,
            Some("-V" | "--version") => return Ok(Options::Version),
            Some("-h" | "--help") => return Ok(Options::Help),
            _ => return Err(format!("unexpected argument: {}", arg.to_string_lossy())),
        }
    }
    Ok(if info {
        Options::Info(path)
    } else {
        Options::Bar(path)
    })
}
