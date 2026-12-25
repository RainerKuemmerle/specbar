use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use specbar::{Config, supervise};

fn main() -> ExitCode {
    // Started by a bar to draw a single icon.
    if let Some(status) = specbar::icons::helper::serve() {
        return status;
    }
    // What was started supervises; the bar is a child of it. Without that, this one is the bar.
    if !supervise::is_bar()
        && let Some(status) = supervise::run()
    {
        return ExitCode::from(status);
    }
    let path = match config_argument(std::env::args_os().skip(1)) {
        Ok(path) => path,
        Err(message) => {
            eprintln!("specbar: {message}");
            return ExitCode::from(2);
        }
    };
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

/// The path given with `-c` or `--config`, the only option.
fn config_argument(mut args: impl Iterator<Item = OsString>) -> Result<Option<PathBuf>, String> {
    let mut path = None;
    while let Some(arg) = args.next() {
        if arg == "-c" || arg == "--config" {
            let value = args
                .next()
                .ok_or_else(|| format!("{} needs a path", arg.to_string_lossy()))?;
            path = Some(value.into());
        } else {
            return Err(format!("unexpected argument: {}", arg.to_string_lossy()));
        }
    }
    Ok(path)
}
