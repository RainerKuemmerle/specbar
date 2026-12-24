//! Desktop entries, as far as a launcher needs them:
//! <https://specifications.freedesktop.org/desktop-entry/latest/>.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// No desktop entry needs more than this.
const MAX_FILE: u64 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// In the user's language, or the file's name.
    pub name: String,
    /// The program and its arguments, with the field codes resolved. Never empty.
    pub exec: Vec<String>,
    /// A theme icon name or an absolute path.
    pub icon: Option<String>,
    /// The working directory.
    pub path: Option<PathBuf>,
    pub terminal: bool,
}

/// The `lang_COUNTRY@MODIFIER` of the messages, from the environment.
pub fn locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default()
}

/// The locale keys to look for, best first.
fn locale_keys(locale: &str) -> Vec<String> {
    let (rest, modifier) = locale.split_once('@').map_or((locale, None), |(l, m)| {
        (l, Some(m).filter(|m| !m.is_empty()))
    });
    let rest = rest.split('.').next().unwrap_or_default();
    let (language, country) = rest
        .split_once('_')
        .map_or((rest, None), |(l, c)| (l, Some(c)));
    if matches!(language, "" | "C" | "POSIX") {
        return Vec::new();
    }
    let mut keys = Vec::new();
    if let (Some(country), Some(modifier)) = (country, modifier) {
        keys.push(format!("{language}_{country}@{modifier}"));
    }
    if let Some(country) = country {
        keys.push(format!("{language}_{country}"));
    }
    if let Some(modifier) = modifier {
        keys.push(format!("{language}@{modifier}"));
    }
    keys.push(language.to_owned());
    keys
}

/// Reads the entry of `file`. The error says why there is nothing to launch.
pub fn load(file: &Path, locale: &str) -> Result<Entry, String> {
    let data = crate::file::read(file, MAX_FILE).map_err(|e| e.to_string())?;
    // A bad byte in some translation is no reason to drop the entry.
    let text = String::from_utf8_lossy(&data);
    let (entry, try_exec) = parse(&text, file, locale)?;
    match try_exec {
        Some(program) if !found(&program, std::env::var_os("PATH").as_deref()) => {
            Err(format!("TryExec: {program:?} is not installed"))
        }
        _ => Ok(entry),
    }
}

/// Whether `program`, a path or a name looked up in `path`, can be executed.
fn found(program: &str, path: Option<&std::ffi::OsStr>) -> bool {
    let executable = |file: &Path| {
        std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return executable(Path::new(program));
    }
    path.is_some_and(|path| std::env::split_paths(path).any(|dir| executable(&dir.join(program))))
}

/// Further files of one directory are not looked at.
pub const MAX_FILES: usize = 4096;
/// Directories below `applications` that are looked into.
const MAX_DEPTH: u32 = 2;
/// Characters of a name that a menu keeps, and of the keywords.
const MAX_NAME: usize = 200;
const MAX_KEYWORDS: usize = 1000;
/// Bytes of a command line, an icon name or a directory beyond which a menu leaves the entry out.
const MAX_COMMAND: usize = 8192;

/// What the walk of an `applications` directory comes across.
pub enum Found<'a> {
    /// A directory, before it is read. It need not exist.
    Dir(&'a Path),
    /// A `.desktop` file and its id: the path below the directory with `-` for `/`.
    File { path: &'a Path, id: &'a str },
}

/// Walks an `applications` directory in the order of the names.
pub fn walk(dir: &Path, found: &mut impl FnMut(Found<'_>)) {
    walk_below(dir, "", 0, found);
}

fn walk_below(dir: &Path, prefix: &str, depth: u32, found: &mut impl FnMut(Found<'_>)) {
    found(Found::Dir(dir));
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .take(MAX_FILES)
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect();
    paths.sort();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if depth < MAX_DEPTH {
                walk_below(&path, &format!("{prefix}{name}-"), depth + 1, found);
            }
        } else if let Some(stem) = name.strip_suffix(".desktop") {
            let id = format!("{prefix}{stem}");
            found(Found::File {
                path: &path,
                id: &id,
            });
        }
    }
}

/// An application as a menu lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub entry: Entry,
    /// What it is, such as "Text Editor"; empty for none. In the user's language, as below.
    pub generic: String,
    /// Separated by `;`.
    pub keywords: String,
    /// The `Categories`, separated by `;`.
    pub categories: String,
}

/// Whom a menu is for: the language, the desktops of `XDG_CURRENT_DESKTOP` and the `PATH`.
#[derive(Default)]
pub struct Reader {
    pub locale: String,
    pub desktops: Vec<String>,
    pub path: Option<std::ffi::OsString>,
}

impl Reader {
    pub fn from_env() -> Self {
        let desktops = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        Self {
            locale: locale(),
            desktops: desktops
                .split(':')
                .filter(|d| !d.is_empty())
                .map(str::to_owned)
                .collect(),
            path: std::env::var_os("PATH"),
        }
    }

    /// The entry of `file` if a menu is to show it.
    pub fn listed(&self, file: &Path) -> Option<Listed> {
        let data = crate::file::read(file, MAX_FILE).ok()?;
        self.parse_listed(&String::from_utf8_lossy(&data), file)
    }

    fn parse_listed(&self, text: &str, file: &Path) -> Option<Listed> {
        let (mut entry, try_exec) = parse(text, file, &self.locale).ok()?;
        let keys = locale_keys(&self.locale);
        let mut generic = Localized::default();
        let mut keywords = Localized::default();
        let mut categories = String::new();
        let mine = |list: &str| {
            list.split(';')
                .any(|d| self.desktops.iter().any(|mine| mine == d))
        };
        for (key, value) in entry_lines(text) {
            match key {
                "NoDisplay" if value == "true" => return None,
                "OnlyShowIn" if !mine(&value) => return None,
                "NotShowIn" if mine(&value) => return None,
                "Categories" => categories = value,
                _ => {
                    generic.offer(&keys, "GenericName", key, &value);
                    keywords.offer(&keys, "Keywords", key, &value);
                }
            }
        }
        if try_exec.is_some_and(|program| !found(&program, self.path.as_deref())) {
            return None;
        }
        let command: usize = entry.exec.iter().map(String::len).sum();
        let path = entry.path.as_ref().map_or(0, |p| p.as_os_str().len());
        let icon = entry.icon.as_ref().map_or(0, String::len);
        if command.max(path).max(icon) > MAX_COMMAND {
            return None;
        }
        entry.name = bounded(&entry.name, MAX_NAME);
        Some(Listed {
            entry,
            generic: bounded(&generic.value(), MAX_NAME),
            keywords: bounded(&keywords.value(), MAX_KEYWORDS),
            categories: bounded(&categories, MAX_KEYWORDS),
        })
    }
}

/// The best of the translations of one key.
#[derive(Default)]
struct Localized(Option<(usize, String)>);

impl Localized {
    /// Takes `value` if `line_key` is `key` in a better language of `keys`, best first, than
    /// what it has. The untranslated key ranks behind all.
    fn offer(&mut self, keys: &[String], key: &str, line_key: &str, value: &str) {
        let Some(rest) = line_key.strip_prefix(key) else {
            return;
        };
        let rank = if rest.is_empty() {
            Some(keys.len())
        } else {
            rest.strip_prefix('[')
                .and_then(|k| k.strip_suffix(']'))
                .and_then(|k| keys.iter().position(|key| key == k))
        };
        if let Some(rank) = rank
            && self.0.as_ref().is_none_or(|(best, _)| rank < *best)
        {
            self.0 = Some((rank, value.to_owned()));
        }
    }

    fn value(self) -> String {
        self.0.map(|(_, value)| value).unwrap_or_default()
    }
}

/// At most `max` characters of `text`, without control characters.
fn bounded(text: &str, max: usize) -> String {
    text.chars()
        .take(max)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// What tells whose window is whose, read from the entry of `file`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Identity {
    pub icon: Option<String>,
    /// `StartupWMClass`: the application id of its windows, if not the file's name.
    pub wm_class: Option<String>,
    /// The file name of the program the entry starts, unless that says nothing about whose
    /// windows these are: an interpreter, a wrapper, or a program in a terminal.
    pub program: Option<String>,
    /// `NoDisplay`: a helper, such as a handler of links, rather than the application.
    pub hidden_from_menus: bool,
}

/// These run other programs, so their name is that of no application.
const WRAPPERS: [&str; 9] = [
    "bash", "env", "flatpak", "java", "perl", "python", "python3", "sh", "snap",
];

/// The program of an `Exec` value: its first word after `env` and variables.
fn program(exec: &str, file: &Path) -> Option<String> {
    let words = arguments(exec, "", None, file).ok()?;
    let word = words
        .iter()
        .map(|w| w.rsplit('/').next().unwrap_or_default())
        .zip(&words)
        .find(|(name, word)| *name != "env" && !word.contains('=') && !word.starts_with('-'))?
        .0;
    Some(word.to_owned()).filter(|w| !w.is_empty() && !WRAPPERS.contains(&w.as_str()))
}

/// `None` for what cannot be read or is `Hidden`. No program is needed, unlike for [`load`].
pub fn identity(file: &Path) -> Option<Identity> {
    let data = crate::file::read(file, MAX_FILE).ok()?;
    let mut identity = Identity::default();
    let (mut exec, mut terminal) = (None, false);
    for (key, value) in entry_lines(&String::from_utf8_lossy(&data)) {
        let value = Some(value).filter(|v| !v.is_empty());
        match key {
            "Icon" => identity.icon = value,
            "StartupWMClass" => identity.wm_class = value,
            "Exec" => exec = value,
            "Terminal" => terminal = value.as_deref() == Some("true"),
            "NoDisplay" => identity.hidden_from_menus = value.as_deref() == Some("true"),
            "Hidden" if value.as_deref() == Some("true") => return None,
            _ => {}
        }
    }
    if !terminal {
        identity.program = exec.and_then(|exec| program(&exec, file));
    }
    Some(identity)
}

/// The keys and unescaped values of the `[Desktop Entry]` group.
fn entry_lines(text: &str) -> impl Iterator<Item = (&str, String)> {
    let mut in_entry = false;
    text.lines().filter_map(move |line| {
        if line.starts_with('[') {
            in_entry = line.trim_end() == "[Desktop Entry]";
            return None;
        }
        if !in_entry || line.starts_with('#') {
            return None;
        }
        let (key, value) = line.split_once('=')?;
        Some((key.trim_end(), unescape(value.trim_start())))
    })
}

/// Returns the entry and its `TryExec`.
fn parse(text: &str, file: &Path, locale: &str) -> Result<(Entry, Option<String>), String> {
    let keys = locale_keys(locale);
    let seen_entry = text.lines().any(|l| l.trim_end() == "[Desktop Entry]");
    let mut name = Localized::default();
    let [mut exec, mut icon, mut path, mut try_exec, mut kind] = [const { None::<String> }; 5];
    let [mut terminal, mut hidden] = [false; 2];
    for (key, value) in entry_lines(text) {
        match key {
            "Exec" => exec = Some(value),
            "Icon" => icon = Some(value),
            "Path" => path = Some(value),
            "TryExec" => try_exec = Some(value),
            "Type" => kind = Some(value),
            "Terminal" => terminal = value == "true",
            "Hidden" => hidden = value == "true",
            _ => name.offer(&keys, "Name", key, &value),
        }
    }
    if !seen_entry {
        return Err("no [Desktop Entry] group".to_owned());
    }
    if hidden {
        return Err("the entry is Hidden".to_owned());
    }
    if kind.is_some_and(|k| k != "Application") {
        return Err("the entry is not an application".to_owned());
    }
    let name = name.0.map(|(_, n)| n).unwrap_or_else(|| {
        file.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    });
    let icon = icon.filter(|i| !i.is_empty());
    let exec = exec.ok_or("no Exec key")?;
    let exec = arguments(&exec, &name, icon.as_deref(), file)?;
    let entry = Entry {
        name,
        exec,
        icon,
        path: path.filter(|p| !p.is_empty()).map(PathBuf::from),
        terminal,
    };
    Ok((entry, try_exec.filter(|t| !t.is_empty())))
}

/// The escapes of string values.
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => out.extend(['\\', other]),
            None => out.push('\\'),
        }
    }
    out
}

/// Splits an `Exec` value into arguments and resolves the field codes, with no file or URL.
fn arguments(
    exec: &str,
    name: &str,
    icon: Option<&str>,
    file: &Path,
) -> Result<Vec<String>, String> {
    let mut words: Vec<(String, bool)> = Vec::new();
    let mut chars = exec.chars().peekable();
    loop {
        while chars.next_if(|c| matches!(c, ' ' | '\t' | '\n')).is_some() {}
        if chars.peek().is_none() {
            break;
        }
        let mut word = String::new();
        let mut quoted = false;
        while let Some(c) = chars.next_if(|c| !matches!(c, ' ' | '\t' | '\n')) {
            if c != '"' {
                word.push(c);
                continue;
            }
            quoted = true;
            loop {
                match chars.next() {
                    Some('"') => break,
                    Some('\\') => match chars.next() {
                        Some(c @ ('"' | '`' | '$' | '\\')) => word.push(c),
                        Some(c) => word.extend(['\\', c]),
                        None => return Err("Exec: unterminated quote".to_owned()),
                    },
                    Some(c) => word.push(c),
                    None => return Err("Exec: unterminated quote".to_owned()),
                }
            }
        }
        words.push((word, quoted));
    }

    let mut arguments = Vec::new();
    for (word, quoted) in words {
        if !quoted && word == "%i" {
            if let Some(icon) = icon {
                arguments.extend(["--icon".to_owned(), icon.to_owned()]);
            }
            continue;
        }
        let mut out = String::new();
        let mut dropped = false;
        let mut chars = word.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('%') => out.push('%'),
                Some('c') => out.push_str(name),
                Some('k') => out.push_str(&file.to_string_lossy()),
                // Files and URLs, of which there are none, and the deprecated codes.
                Some('f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm' | 'i') => {
                    dropped = true;
                }
                // Such as `date +%s` in a quoted shell command.
                Some(other) if quoted => out.extend(['%', other]),
                None if quoted => out.push('%'),
                _ => return Err(format!("Exec: invalid field code in {word:?}")),
            }
        }
        // A code that stood alone leaves no empty argument behind.
        if !(dropped && out.is_empty()) {
            arguments.push(out);
        }
    }
    if arguments.first().is_none_or(String::is_empty) {
        return Err("Exec names no program".to_owned());
    }
    if arguments.iter().any(|a| a.contains('\0')) {
        return Err("Exec contains a NUL byte".to_owned());
    }
    Ok(arguments)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(body: &str, locale: &str) -> Result<Entry, String> {
        let text = format!("[Desktop Entry]\n{body}");
        parse(&text, Path::new("/apps/thing.desktop"), locale).map(|(entry, _)| entry)
    }

    fn exec(line: &str) -> Result<Vec<String>, String> {
        entry(&format!("Name=My App\nIcon=my icon\nExec={line}\n"), "C").map(|e| e.exec)
    }

    #[test]
    fn keys_of_the_entry_group_only() {
        let text = "# comment\n[Desktop Entry]\nType=Application\nName = Thing\nExec=thing --x\n\
                    Icon=thing-icon\nPath=/tmp\nTerminal=true\nNoDisplay=true\nTryExec=thing\n\
                    [Desktop Action new]\nName=Other\nExec=other\nIcon=other\n";
        let (entry, try_exec) = parse(text, Path::new("/a.desktop"), "C").unwrap();
        assert_eq!(
            entry,
            Entry {
                name: "Thing".to_owned(),
                exec: vec!["thing".to_owned(), "--x".to_owned()],
                icon: Some("thing-icon".to_owned()),
                path: Some("/tmp".into()),
                terminal: true,
            }
        );
        assert_eq!(try_exec.as_deref(), Some("thing"));
    }

    #[test]
    fn the_name_follows_the_locale() {
        let body = "Name[de]=de\nName=plain\nName[de_AT]=at\nName[sr@latin]=latin\nExec=x\n";
        for (locale, name) in [
            ("de_AT.UTF-8", "at"),
            ("de_DE.UTF-8", "de"),
            ("de", "de"),
            ("sr_RS@latin", "latin"),
            ("fr_FR", "plain"),
            ("C.UTF-8", "plain"),
            ("", "plain"),
        ] {
            assert_eq!(entry(body, locale).unwrap().name, name, "{locale}");
        }
        assert_eq!(entry("Exec=x\n", "C").unwrap().name, "thing");
    }

    #[test]
    fn exec_is_split_as_the_specification_says() {
        assert_eq!(exec("a  b\tc").unwrap(), ["a", "b", "c"]);
        assert_eq!(
            exec(r#""/opt/My App/run" "a b" "" x"y z"w"#).unwrap(),
            ["/opt/My App/run", "a b", "", "xy zw"]
        );
        // The value's string escapes apply first: `\\\\$` is `\\$` in the file's words.
        assert_eq!(
            exec(r#"a "\\$HOME \\" \\\\ \\`""#).unwrap(),
            ["a", r#"$HOME " \ `"#]
        );
        assert_eq!(exec(r"a\sb c").unwrap(), ["a", "b", "c"]);
        // nothing is expanded or run by a shell
        assert_eq!(
            exec("a $HOME ; rm -rf * | b").unwrap(),
            ["a", "$HOME", ";", "rm", "-rf", "*", "|", "b"]
        );
    }

    #[test]
    fn field_codes_without_files() {
        assert_eq!(exec("app %U").unwrap(), ["app"]);
        assert_eq!(exec("app -- %F %f %u").unwrap(), ["app", "--"]);
        assert_eq!(
            exec("app --file=%f 100%%").unwrap(),
            ["app", "--file=", "100%"]
        );
        assert_eq!(
            exec("app %i %c %k").unwrap(),
            ["app", "--icon", "my icon", "My App", "/apps/thing.desktop"]
        );
        assert_eq!(
            exec(r#"sh -c "date +%s""#).unwrap(),
            ["sh", "-c", "date +%s"]
        );
    }

    #[test]
    fn unusable_entries_are_refused() {
        for body in [
            "",
            "Name=x\n",
            "Exec=\n",
            "Exec=%F\n",
            "Exec=\"\"\n",
            "Exec=a \"b\n",
            "Exec=a \"b\\\n",
            "Exec=a %z\n",
            "Exec=a 100%\n",
            "Exec=a\0b\n",
            "Exec=a\nHidden=true\n",
            "Exec=a\nType=Link\n",
        ] {
            assert!(entry(body, "C").is_err(), "{body:?}");
        }
        assert!(parse("Exec=a\n", Path::new("x"), "C").is_err());
        assert!(load(Path::new("/nonexistent.desktop"), "C").is_err());
        assert!(load(Path::new("/dev/zero"), "C").is_err());
    }

    #[test]
    fn identity_needs_no_program() {
        let file = std::env::temp_dir().join(format!("specbar-id-{}", std::process::id()));
        let write = |text: &str| std::fs::write(&file, text).unwrap();
        write("[Desktop Entry]\nIcon=i\nStartupWMClass=C\n[Other]\nIcon=no\n");
        let identity = |icon: &str, class: &str| Identity {
            icon: Some(icon.to_owned()),
            wm_class: Some(class.to_owned()),
            ..Identity::default()
        };
        assert_eq!(super::identity(&file), Some(identity("i", "C")));
        write("[Desktop Entry]\nIcon=\n");
        assert_eq!(super::identity(&file), Some(Identity::default()));
        write("[Desktop Entry]\nIcon=i\nHidden=true\n");
        assert_eq!(super::identity(&file), None);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(super::identity(&file), None);
    }

    #[test]
    fn try_exec_looks_in_the_path() {
        let path = std::ffi::OsString::from("/nonexistent:/bin");
        assert!(found("sh", Some(&path)));
        assert!(found("/bin/sh", None));
        assert!(!found("no-such-program", Some(&path)));
        assert!(!found("/etc/hostname", Some(&path)));
        assert!(!found("sh", None));
    }

    #[test]
    fn a_menu_lists_what_is_for_it() {
        let reader = Reader {
            locale: "de_DE.UTF-8".to_owned(),
            desktops: vec!["labwc".to_owned(), "wlroots".to_owned()],
            path: Some("/bin".into()),
        };
        let listed = |body: &str| {
            let text = format!("[Desktop Entry]\nType=Application\nName=N\nExec=x\n{body}");
            reader.parse_listed(&text, Path::new("/a.desktop"))
        };
        let full = listed(
            "GenericName=Editor\nGenericName[de]=Bearbeiter\nKeywords[de]=a;b;\n\
             Keywords=c;\nCategories=Utility;\n",
        )
        .unwrap();
        assert_eq!(full.generic, "Bearbeiter");
        assert_eq!(full.keywords, "a;b;");
        assert_eq!(full.categories, "Utility;");
        for shown in [
            "",
            "OnlyShowIn=GNOME;labwc;\n",
            "NotShowIn=GNOME;KDE;\n",
            "TryExec=sh\n",
            "NoDisplay=false\n",
        ] {
            assert!(listed(shown).is_some(), "{shown:?}");
        }
        for hidden in [
            "NoDisplay=true\n",
            "Hidden=true\n",
            "OnlyShowIn=GNOME;KDE;\n",
            "OnlyShowIn=\n",
            "NotShowIn=wlroots;\n",
            "TryExec=no-such-program\n",
        ] {
            assert!(listed(hidden).is_none(), "{hidden:?}");
        }
        let long = "n".repeat(10_000);
        assert_eq!(
            listed(&format!("Name[de]={long}\n"))
                .unwrap()
                .entry
                .name
                .len(),
            MAX_NAME
        );
        assert!(listed(&format!("Icon={long}\n")).is_none());
        assert!(reader.listed(Path::new("/dev/zero")).is_none());
    }

    #[test]
    fn the_walk_makes_ids_and_bounds_its_depth() {
        let temp = crate::icons::theme::tests::Temp::new("walk");
        for file in [
            "a.desktop",
            "k/b.desktop",
            "k/l/c.desktop",
            "k/l/m/d.desktop",
            "no.txt",
        ] {
            temp.write(file, "");
        }
        let (mut ids, mut dirs) = (Vec::new(), 0);
        walk(&temp.0, &mut |found| match found {
            Found::File { id, .. } => ids.push(id.to_owned()),
            Found::Dir(_) => dirs += 1,
        });
        assert_eq!(ids, ["a", "k-b", "k-l-c"]);
        assert_eq!(dirs, 3);
    }
}
