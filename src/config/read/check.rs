//! Checking a file without a bar: everything that is wrong with it, and what is odd about it.

use std::io;
use std::path::{Path, PathBuf};

use super::{Config, default_path, read_source, themes_beside, warn};
use crate::config::report::Report;

/// What a check found.
#[derive(Debug)]
pub struct Checked {
    /// The file that a bar would read; `None` without one to look for.
    pub file: Option<PathBuf>,
    /// Whether it is there. Without the default file the defaults apply.
    pub exists: bool,
    /// `None` with mistakes.
    pub config: Option<Config>,
    /// The mistakes, or else the warnings.
    pub report: Report,
}

impl Config {
    /// Reads the file as [`Self::load`] does, and says all that is wrong with it. A file without
    /// mistakes also gets its warnings: with them, much of what follows from one would be told.
    pub fn check(explicit: Option<&Path>) -> Checked {
        let (file, required) = match explicit {
            Some(path) => (Some(path.to_owned()), true),
            None => (default_path(), false),
        };
        let mut checked = Checked {
            file,
            exists: false,
            config: None,
            report: Report::default(),
        };
        let Some(path) = &checked.file else {
            checked.config = Some(Self::default());
            return checked;
        };
        let source = match read_source(path) {
            Ok(source) => source,
            Err((e, _)) if !required && e.kind() == io::ErrorKind::NotFound => {
                checked.config = Some(Self::default());
                return checked;
            }
            Err((_, finding)) => {
                checked.report.mistakes.push(*finding);
                return checked;
            }
        };
        checked.exists = true;
        let built = Self::build(&source, Some(&themes_beside(path)), None);
        checked.report.mistakes = built.mistakes;
        checked.report.more = built.more;
        match built.config {
            Some(config) if checked.report.mistakes.is_empty() => {
                if let Some(defaults) = built.defaults {
                    checked.report.warnings = warn::warnings(&source, &config, &defaults.config());
                    Report::order(&mut checked.report.warnings);
                }
                checked.config = Some(config);
            }
            _ => Report::order(&mut checked.report.mistakes),
        }
        checked
    }
}
