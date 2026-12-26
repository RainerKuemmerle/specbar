//! The configuration file: format, defaults and validation.
//! See `specs/002-bar-with-clock/contracts/config.md` and
//! `specs/003-launcher/contracts/config.md`, `specs/004-taskbar/contracts/config.md`,
//! `specs/005-workspace-taskbars/contracts/config.md` and
//! `specs/006-tooltips/contracts/config.md` and `specs/014-calendar/contracts/config.md`; all
//! keys are in `docs/configuration.md`.

mod defaults;
mod read;
mod tables;
mod types;
mod values;

pub use read::Invalid;
pub use types::*;

/// What is wrong with `text`, for the tests.
#[cfg(test)]
fn error(text: &str) -> String {
    Config::parse(text).unwrap_err().to_string()
}
