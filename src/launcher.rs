//! The applications of the launcher and the commands that start them.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::Command;

use crate::desktop::{self, Entry};

/// Where the activation token goes: the Wayland name and the older X11 one.
const TOKEN_VARIABLES: [&str; 2] = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"];

/// Reads the entries of the configured files, their names for `locale`. One that cannot be used is reported and left out.
pub fn load(files: &[String], locale: &str) -> Vec<Entry> {
    let home = std::env::var_os("HOME");
    files
        .iter()
        .filter_map(|file| {
            let path = expand(file, home.as_deref());
            desktop::load(&path, locale)
                .map_err(|e| eprintln!("specbar: {}: {e}", path.display()))
                .ok()
        })
        .collect()
}

/// A leading `~` is the home directory.
pub(crate) fn expand(file: &str, home: Option<&OsStr>) -> PathBuf {
    match (file.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => file.into(),
    }
}

/// The command that starts `entry`, in `terminal` if it wants one. Nothing goes through a shell.
pub fn command(entry: &Entry, terminal: &[String]) -> Command {
    let mut words = Vec::new();
    if entry.terminal {
        words.extend(terminal);
    }
    words.extend(&entry.exec);
    // Neither is empty.
    let mut command = Command::new(words.first().map_or("", |w| w.as_str()));
    command.args(words.iter().skip(1));
    if let Some(path) = &entry.path {
        command.current_dir(path);
    }
    set_token(&mut command, None);
    command
}

/// Passes an activation token to the command, or removes the ones that the bar itself inherited,
/// which are of no use to anyone else.
pub fn set_token(command: &mut Command, token: Option<&str>) {
    for variable in TOKEN_VARIABLES {
        match token {
            Some(token) => command.env(variable, token),
            None => command.env_remove(variable),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(terminal: bool) -> Entry {
        Entry {
            name: "Thing".to_owned(),
            exec: ["thing", "a b", "$HOME"].map(str::to_owned).to_vec(),
            icon: None,
            path: Some("/tmp".into()),
            terminal,
        }
    }

    fn words(command: &Command) -> Vec<&str> {
        std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|w| w.to_str().unwrap())
            .collect()
    }

    fn variables(command: &Command) -> Vec<(&str, Option<&str>)> {
        command
            .get_envs()
            .map(|(k, v)| (k.to_str().unwrap(), v.and_then(OsStr::to_str)))
            .collect()
    }

    #[test]
    fn arguments_directory_and_terminal() {
        let terminal = ["term".to_owned(), "-e".to_owned()];
        let plain = command(&entry(false), &terminal);
        assert_eq!(words(&plain), ["thing", "a b", "$HOME"]);
        assert_eq!(plain.get_current_dir(), Some("/tmp".as_ref()));
        let in_terminal = command(&entry(true), &terminal);
        assert_eq!(words(&in_terminal), ["term", "-e", "thing", "a b", "$HOME"]);
    }

    #[test]
    fn the_token_is_passed_or_removed() {
        let mut command = command(&entry(false), &[]);
        assert_eq!(
            variables(&command),
            [("DESKTOP_STARTUP_ID", None), ("XDG_ACTIVATION_TOKEN", None)]
        );
        set_token(&mut command, Some("abc"));
        assert_eq!(
            variables(&command),
            [
                ("DESKTOP_STARTUP_ID", Some("abc")),
                ("XDG_ACTIVATION_TOKEN", Some("abc"))
            ]
        );
    }

    #[test]
    fn missing_files_are_left_out_and_tilde_is_home() {
        assert!(load(&["/nonexistent.desktop".to_owned()], "").is_empty());
        let home = Some(OsStr::new("/home/u"));
        assert_eq!(expand("~/a/b", home), PathBuf::from("/home/u/a/b"));
        assert_eq!(expand("/a/~", home), PathBuf::from("/a/~"));
        assert_eq!(expand("~x", home), PathBuf::from("~x"));
        assert_eq!(expand("~/a", None), PathBuf::from("~/a"));
    }
}
