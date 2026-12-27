//! `specbar --check`: says what is wrong with the configuration, without a bar, a compositor or
//! a bus, and without starting anything or writing anywhere.

use std::fmt::Write as _;
use std::path::Path;

use crate::config::{Checked, Config, Finding, Paint};
use crate::i18n::Words;
use crate::script::translations::Folder;

/// The status for warnings alone, where one is asked for.
pub const WARNINGS_STATUS: u8 = 3;

/// The check of the file and of what it names: the translations of its scripts.
pub fn check(explicit: Option<&Path>) -> Checked {
    let mut checked = Config::check(explicit);
    let Some(config) = &checked.config else {
        return checked;
    };
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let words = Words::choose(&config.language, var);
    let home = std::env::var_os("HOME");
    let file = checked.file.as_deref();
    let base = file.map(|file| std::path::absolute(file).unwrap_or_else(|_| file.to_owned()));
    let base = base
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(Path::new(""));
    for (name, script) in &config.scripts {
        let folder = Folder::of(
            script.translations.as_deref(),
            &script.spec.exec,
            home.as_deref(),
            base,
        );
        let problems = folder.read(&words).map(|(_, problems)| problems);
        let warnings = problems.unwrap_or_default().into_iter();
        checked
            .report
            .warnings
            .extend(warnings.map(|problem| Finding {
                source: None,
                span: None,
                key: format!("script.{name}"),
                what: format!("translations: {problem}"),
                help: None,
            }));
    }
    checked
}

/// What is said of the whole, after the findings.
fn verdict(checked: &Checked) -> String {
    let mut out = String::from("specbar: ");
    match &checked.file {
        Some(file) if checked.exists || !checked.report.mistakes.is_empty() => {
            let _ = write!(out, "{}: ", file.display());
        }
        Some(file) => {
            let _ = write!(out, "no {}, the defaults apply: ", file.display());
        }
        None => out.push_str("the defaults: "),
    }
    if checked.report.mistakes.is_empty() {
        out.push_str("no mistakes");
        if !checked.report.warnings.is_empty() {
            let _ = write!(out, ", {}", checked.report.count());
        }
    } else {
        out.push_str(&checked.report.count());
    }
    crate::config::clean(&out)
}

/// What `--check` prints and its status.
pub struct Outcome {
    /// For standard error.
    pub findings: String,
    /// For standard output if the file is good, else for standard error.
    pub verdict: String,
    pub good: bool,
    pub status: u8,
}

pub fn run(explicit: Option<&Path>, warnings_status: bool, paint: Paint) -> Outcome {
    let checked = check(explicit);
    let good = checked.report.mistakes.is_empty();
    let status = match (good, checked.report.warnings.is_empty()) {
        (false, _) => 1,
        (true, false) if warnings_status => WARNINGS_STATUS,
        (true, _) => 0,
    };
    Outcome {
        findings: checked.report.render(paint),
        verdict: verdict(&checked) + "\n",
        good,
        status,
    }
}
