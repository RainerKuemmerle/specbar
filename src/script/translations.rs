//! The translations of a script: a folder with a file for each language, in the format of the
//! bar's own, beside the script or where its table says. No Wayland. See
//! `specs/033-script-translations/`.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use crate::file;
use crate::i18n::{ScriptFile, Words};

/// Of one file.
const MAX_FILE: u64 = 64 << 10;
/// The folder beside a script.
const FOLDER: &str = "translations";
/// Their first argument is the script.
const INTERPRETERS: [&str; 12] = [
    "sh", "bash", "dash", "zsh", "ksh", "fish", "python", "python3", "perl", "ruby", "lua", "node",
];

/// What a script is told, and what is wrong with its translations.
pub type Told = (Vec<(String, String)>, Vec<String>);

/// A word of a command line.
#[derive(Default)]
struct Word {
    text: String,
    /// Without a variable, a command substitution or a pattern: it is what it says.
    literal: bool,
    /// Begins with a `~` that the shell expands.
    tilde: bool,
    /// `NAME=value`.
    assignment: bool,
}

/// The words of a command line as the shell splits them; `None` for one with more to it than a
/// single command: an operator or a redirection, or a quote that does not end.
fn words(command: &str) -> Option<Vec<Word>> {
    let mut words = Vec::new();
    let mut chars = command.chars().peekable();
    let mut word: Option<Word> = None;
    // How much of the word is unquoted from its start.
    let mut bare = 0;
    let mut quoted = false;
    loop {
        let next = chars.next();
        if matches!(next, None | Some(' ' | '\t')) || next == Some('#') && word.is_none() {
            if let Some(mut done) = word.take() {
                let name = done.text[..bare].split_once('=').map(|(name, _)| name);
                done.assignment = name.is_some_and(|name| {
                    let starts = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
                    starts && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                });
                words.push(done);
            }
            (bare, quoted) = (0, false);
            match next {
                // A comment takes the rest of its line, and there is no second one.
                Some('#') | None => return Some(words),
                _ => continue,
            }
        }
        let c = next?;
        if matches!(c, '|' | '&' | ';' | '<' | '>' | '(' | ')' | '\n') {
            return None;
        }
        let word = word.get_or_insert_with(|| Word {
            literal: true,
            tilde: c == '~',
            ..Word::default()
        });
        match c {
            '\'' => {
                quoted = true;
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => word.text.push(c),
                    }
                }
            }
            '"' => {
                quoted = true;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' if matches!(chars.peek(), Some('"' | '\\' | '$' | '`')) => {
                            word.text.extend(chars.next());
                        }
                        c => {
                            word.literal &= !matches!(c, '$' | '`');
                            word.text.push(c);
                        }
                    }
                }
            }
            '\\' => {
                quoted = true;
                word.text.extend(chars.next().filter(|c| *c != '\n'));
            }
            c => {
                word.literal &= !matches!(c, '$' | '`' | '*' | '?' | '[');
                word.text.push(c);
                if !quoted {
                    bare = word.text.len();
                }
            }
        }
    }
}

/// The name of the program that a word is.
fn name(word: &Word) -> Option<&str> {
    let path = Path::new(&word.text);
    let plain = word.literal && (path.is_absolute() || !word.text.contains('/'));
    plain.then(|| path.file_name()?.to_str()).flatten()
}

/// The script that `command` runs, if that can be told without running anything.
pub fn script_file(command: &str, home: Option<&OsStr>) -> Option<PathBuf> {
    let words = words(command)?;
    let mut words = words.iter().skip_while(|word| word.assignment);
    let mut word = words.next()?;
    if name(word) == Some("env") {
        word = words.find(|word| !word.assignment)?;
    }
    if name(word).is_some_and(|name| INTERPRETERS.contains(&name)) {
        word = words.next()?;
    }
    if !word.literal {
        None
    } else if word.tilde {
        let rest = word.text.strip_prefix("~/")?;
        Some(Path::new(home?).join(rest.trim_start_matches('/')))
    } else {
        word.text
            .starts_with('/')
            .then(|| PathBuf::from(&word.text))
    }
}

/// What `translations` of the configuration names: a leading `~` is `home`, and a relative path
/// starts at `base`.
fn directory(value: &str, home: Option<&OsStr>, base: &Path) -> PathBuf {
    let rest = value
        .strip_prefix('~')
        .filter(|rest| rest.is_empty() || rest.starts_with('/'));
    match (rest, home) {
        (Some(rest), Some(home)) => Path::new(home).join(rest.trim_start_matches('/')),
        _ => base.join(value),
    }
}

/// Where the translations of one script may be.
#[derive(Debug, PartialEq, Eq)]
pub enum Folder {
    /// As `translations` says.
    Named(PathBuf),
    /// Beside the script: the first of these that is there.
    Beside {
        script: PathBuf,
        folders: Vec<PathBuf>,
    },
    /// No script is seen in the command.
    Unknown,
}

impl Folder {
    /// Of the script that runs `exec` and has `translations` in its table.
    pub fn of(translations: Option<&str>, exec: &str, home: Option<&OsStr>, base: &Path) -> Self {
        if let Some(value) = translations {
            return Self::Named(directory(value, home, base));
        }
        let Some(script) = script_file(exec, home) else {
            return Self::Unknown;
        };
        let beside = |file: &Path| Some(file.parent()?.join(FOLDER));
        let mut folders: Vec<PathBuf> = beside(&script).into_iter().collect();
        let link = std::fs::symlink_metadata(&script).is_ok_and(|found| found.is_symlink());
        if let Some(target) = link.then(|| std::fs::canonicalize(&script).ok()).flatten() {
            folders.extend(beside(&target).filter(|folder| !folders.contains(folder)));
        }
        Self::Beside { script, folders }
    }

    fn folders(&self) -> &[PathBuf] {
        match self {
            Self::Named(folder) => std::slice::from_ref(folder),
            Self::Beside { folders, .. } => folders,
            Self::Unknown => &[],
        }
    }

    /// Which folder it is, for `specbar --info`.
    pub fn told(&self) -> String {
        let none = match self {
            Self::Unknown => "none, no script file is seen in exec".to_owned(),
            Self::Named(folder) => format!("no directory {}", folder.display()),
            Self::Beside { script, .. } => format!("none beside {}", script.display()),
        };
        let found = self.folders().iter().find(|folder| folder.is_dir());
        found.map_or(none, |folder| folder.display().to_string())
    }

    /// What may change the answer of [`Self::read`]: the files of the languages that are asked
    /// for, and the script, which may be a link that is pointed elsewhere.
    pub fn watched(&self, words: &Words) -> Vec<PathBuf> {
        let files = |folder: &PathBuf| {
            let codes = words.candidates().iter().take_while(|code| *code != "en");
            codes
                .map(|code| folder.join(format!("{code}.toml")))
                .collect::<Vec<_>>()
        };
        let mut watched: Vec<PathBuf> = self.folders().iter().flat_map(files).collect();
        if let Self::Beside { script, .. } = self
            && !watched.is_empty()
        {
            watched.push(script.clone());
        }
        watched
    }

    /// What the script is told and what is wrong with its translations; `None` for a script
    /// without any, which is told what every script is.
    pub fn read(&self, words: &Words) -> Option<Told> {
        let mut problems = Vec::new();
        let folder = match self {
            Self::Named(folder) => {
                let found = std::fs::metadata(folder);
                let wrong = match &found {
                    Ok(found) if found.is_dir() => None,
                    Ok(_) => Some("not a directory".to_owned()),
                    Err(e) => Some(e.to_string()),
                };
                let usable = wrong.is_none();
                problems.extend(wrong.map(|what| format!("{}: {what}", folder.display())));
                usable.then_some(folder)
            }
            _ => Some(self.folders().iter().find(|folder| folder.is_dir())?),
        };
        let environment = words.for_script(|code| {
            let path = folder?.join(format!("{code}.toml"));
            one(&path, &mut problems)
        });
        Some((environment, problems))
    }
}

/// One file, if there is one that can be used.
fn one(path: &Path, problems: &mut Vec<String>) -> Option<ScriptFile> {
    let mut problem = |what: &str| problems.push(format!("{}: {what}", path.display()));
    let data = match file::read(path, MAX_FILE) {
        Ok(data) => data,
        // The script has no such language, which is no mistake.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
        Err(e) => {
            problem(&e.to_string());
            return None;
        }
    };
    let Ok(text) = String::from_utf8(data) else {
        problem("not UTF-8");
        return None;
    };
    match ScriptFile::read(&text) {
        Ok((read, wrong)) => {
            if let Some(first) = wrong.first() {
                match wrong.len() - 1 {
                    0 => problem(first),
                    more => problem(&format!("{first} (and {more} more)")),
                }
            }
            Some(read)
        }
        Err(what) => {
            problem(&what);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;

    const GERMAN: &str = "[language]\nplural = 'one_other'\nlocale = 'de_DE'\n[text]\na = 'A'\n";

    fn words_of(language: &str) -> Words {
        Words::choose(language, |_| None)
    }

    fn home() -> Option<&'static OsStr> {
        Some(OsStr::new("/home/u"))
    }

    #[test]
    fn the_script_of_a_command() {
        for (command, file) in [
            ("/a/b.sh", "/a/b.sh"),
            (
                "  ~/bin/backup/backup.sh  -v",
                "/home/u/bin/backup/backup.sh",
            ),
            ("TEMPERATURE=F WIND=mph ~/w.sh 40.00 -30.00", "/home/u/w.sh"),
            ("A='x y' B=$HOME/z C=\"$(x)\" /s", "/s"),
            ("A='x y' B=$HOME/z PATH=\"$HOME\":$PATH /s $1", "/s"),
            ("sh /a/b.sh x", "/a/b.sh"),
            ("bash ~/b.sh", "/home/u/b.sh"),
            ("/bin/sh /a/b.sh", "/a/b.sh"),
            ("/usr/bin/env python3 /a/b.py", "/a/b.py"),
            ("env A=1 python3 /a/b.py", "/a/b.py"),
            ("'/a dir/b.sh' 'x|y;z'", "/a dir/b.sh"),
            ("\"/a dir/b.sh\"", "/a dir/b.sh"),
            ("/a\\ dir/b.sh", "/a dir/b.sh"),
            ("~/'a dir'/b.sh", "/home/u/a dir/b.sh"),
            ("'/a/$x*.sh'", "/a/$x*.sh"),
            ("/a/b.sh # | not a pipe", "/a/b.sh"),
            ("/a/b#c", "/a/b#c"),
        ] {
            let file = (!file.is_empty()).then(|| PathBuf::from(file));
            assert_eq!(script_file(command, home()), file, "{command}");
        }
        for command in [
            "",
            "A=1",
            "date +%H",
            "b.sh",
            "./b.sh",
            "bin/b.sh",
            "$HOME/b.sh",
            "\"$HOME/b.sh\"",
            "${DIR}/b.sh",
            "`which b`",
            "/a/*.sh",
            "~other/b.sh",
            "'~/b.sh'",
            "A=$(x) /a/b.sh",
            "cat /a/b | /a/c",
            "/a/b.sh | head",
            "/a/b.sh && x",
            "/a/b.sh; x",
            "/a/b.sh &",
            "/a/b.sh >/dev/null",
            "(/a/b.sh)",
            "$(/a/b.sh)",
            "/a/b.sh\n/a/c.sh",
            "/a/'b.sh",
            "\"/a/b.sh",
            "sh -c '/a/b.sh'",
            "python3 -u /a/b.py",
            "timeout 5 /a/b.sh",
            "exec /a/b.sh",
        ] {
            let found = script_file(command, home());
            // `timeout` and `exec` among them are bare names.
            assert_eq!(found, None, "{command}");
        }
        assert_eq!(script_file("~/b.sh", None), None);
    }

    #[test]
    fn a_named_folder() {
        let of = |value| directory(value, home(), Path::new("/etc/bar"));
        assert_eq!(of("~/bin/tr"), Path::new("/home/u/bin/tr"));
        assert_eq!(of("~"), Path::new("/home/u"));
        assert_eq!(of("~//x"), Path::new("/home/u/x"));
        assert_eq!(of("/abs"), Path::new("/abs"));
        assert_eq!(of("rel/tr"), Path::new("/etc/bar/rel/tr"));
        assert_eq!(of("~other"), Path::new("/etc/bar/~other"));
    }

    fn told(folder: &Folder, words: &Words) -> Option<(Option<String>, Vec<String>)> {
        let (environment, problems) = folder.read(words)?;
        let word = environment.into_iter().find(|v| v.0 == "SPECBAR_TR_a");
        Some((word.map(|v| v.1), problems))
    }

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("specbar-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::canonicalize(dir).unwrap()
    }

    #[test]
    fn beside_the_script_as_named_and_then_where_it_leads() {
        let dir = dir("beside");
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::create_dir_all(dir.join("store/translations")).unwrap();
        fs::write(dir.join("store/x.sh"), "").unwrap();
        symlink(dir.join("store/x.sh"), dir.join("bin/x.sh")).unwrap();
        let german = words_of("de");
        let exec = format!("{}/bin/x.sh", dir.display());
        let folder = || Folder::of(None, &exec, None, Path::new("/"));
        fs::write(dir.join("store/translations/de.toml"), GERMAN).unwrap();
        let store = Some((Some("A".to_owned()), vec![]));
        assert_eq!(told(&folder(), &german), store);
        // Both places and the link are watched.
        let watched = folder().watched(&german);
        for path in [
            "bin/translations/de.toml",
            "store/translations/de.toml",
            "bin/x.sh",
        ] {
            assert!(watched.contains(&dir.join(path)), "{watched:?}");
        }
        assert!(folder().watched(&words_of("en")).is_empty());
        // Beside the name comes first, even without the language.
        fs::create_dir(dir.join("bin/translations")).unwrap();
        assert_eq!(told(&folder(), &german), Some((None, vec![])));
        fs::remove_dir_all(dir.join("bin/translations")).unwrap();
        // No folder: nothing, and nothing said. Also for a file of that name.
        fs::remove_dir_all(dir.join("store/translations")).unwrap();
        assert_eq!(told(&folder(), &german), None);
        fs::write(dir.join("bin/translations"), "").unwrap();
        assert_eq!(told(&folder(), &german), None);
        assert_eq!(told(&Folder::of(None, "date", None, &dir), &german), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_is_missing_or_broken_is_said_and_odd_files_do_not_block() {
        let dir = dir("tr");
        let german = words_of("de");
        let missing = Folder::Named(dir.join("none"));
        for words in [&german, &words_of("en")] {
            let (word, problems) = told(&missing, words).unwrap();
            assert_eq!((word, problems.len()), (None, 1));
            assert!(problems[0].contains("No such file"), "{problems:?}");
        }
        let named = Folder::Named(dir.clone());
        // No file for the language is no mistake.
        assert_eq!(told(&named, &german), Some((None, vec![])));
        fs::write(dir.join("de.toml"), GERMAN).unwrap();
        assert_eq!(told(&named, &german), Some((Some("A".to_owned()), vec![])));
        assert_eq!(told(&named, &words_of("en")), Some((None, vec![])));
        let file = Folder::Named(dir.join("de.toml"));
        assert!(told(&file, &german).unwrap().1[0].ends_with("not a directory"));

        let broken = |why: &str| {
            let (word, problems) = told(&named, &german).unwrap();
            assert_eq!(word, None, "{why}");
            assert_eq!(problems.len(), 1, "{why}: {problems:?}");
            assert!(problems[0].contains(why), "{why}: {problems:?}");
        };
        fs::write(dir.join("de.toml"), "[text\n").unwrap();
        broken("not TOML");
        fs::write(dir.join("de.toml"), [0xff, 0xfe]).unwrap();
        broken("not UTF-8");
        fs::write(dir.join("de.toml"), "#".repeat(MAX_FILE as usize + 1)).unwrap();
        broken("larger than 65536 bytes");
        fs::remove_file(dir.join("de.toml")).unwrap();
        fs::create_dir(dir.join("de.toml")).unwrap();
        broken("not a regular file");
        fs::remove_dir(dir.join("de.toml")).unwrap();
        // Neither waits: a pipe without a writer, and a file without an end.
        rustix::fs::mkfifoat(rustix::fs::CWD, dir.join("de.toml"), 0o600.into()).unwrap();
        broken("not a regular file");
        fs::remove_file(dir.join("de.toml")).unwrap();
        symlink("/dev/zero", dir.join("de.toml")).unwrap();
        broken("not a regular file");
        // Many mistakes are one message.
        fs::remove_file(dir.join("de.toml")).unwrap();
        fs::write(dir.join("de.toml"), format!("{GERMAN}b = 1\nc = 2\n")).unwrap();
        let (word, problems) = told(&named, &german).unwrap();
        assert_eq!((word, problems.len()), (Some("A".to_owned()), 1));
        assert!(problems[0].ends_with("(and 1 more)"), "{problems:?}");
        fs::remove_dir_all(&dir).unwrap();
    }
}
