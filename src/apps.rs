//! Which icon the windows of an application id get, from the installed desktop entries.
//!
//! The entries are read when the first window needs them. When an id matches none, the
//! directories are looked at again, and read again if one has changed: that is how newly
//! installed applications are found, without a watch or a timer.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use crate::desktop::{self, Identity};
use crate::icons::theme;

/// Further files are not read.
const MAX_FILES: usize = 4096;
/// Directories below `applications` that are looked into.
const MAX_DEPTH: u32 = 2;
/// How many answers are kept.
const MAX_CACHED: usize = 256;

struct App {
    /// The file's name without `.desktop`, in lower case.
    name: String,
    icon: Rc<str>,
    wm_class: Option<String>,
    program: Option<String>,
    hidden_from_menus: bool,
}

struct Index {
    apps: Vec<App>,
    /// The directories read, and when each was last changed.
    stamps: Vec<(PathBuf, Option<SystemTime>)>,
}

/// The `applications` directories, best first.
pub struct Apps {
    dirs: Vec<PathBuf>,
    index: Option<Index>,
    cache: HashMap<String, Rc<str>>,
}

fn modified(dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(dir).and_then(|m| m.modified()).ok()
}

/// The last part of a reverse-DNS name such as `org.example.Thing`.
fn last_segment(name: &str) -> Option<&str> {
    let mut parts = name.rsplit('.');
    let last = parts.next()?;
    (parts.count() >= 2 && !last.is_empty()).then_some(last)
}

impl Index {
    fn read(dirs: &[PathBuf]) -> Self {
        let mut index = Self {
            apps: Vec::new(),
            stamps: Vec::new(),
        };
        // Of files with the same name, the first directory's counts.
        let mut seen = HashSet::new();
        let mut files = 0;
        for dir in dirs {
            index.scan(dir, 0, &mut seen, &mut files);
        }
        index
    }

    fn scan(&mut self, dir: &Path, depth: u32, seen: &mut HashSet<String>, files: &mut usize) {
        // Before reading, so that no change is missed. A missing one may appear later.
        self.stamps.push((dir.to_owned(), modified(dir)));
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
            if path.is_dir() {
                if depth < MAX_DEPTH {
                    self.scan(&path, depth + 1, seen, files);
                }
                continue;
            }
            let Some(name) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(".desktop"))
                .map(str::to_lowercase)
            else {
                continue;
            };
            if *files >= MAX_FILES || !seen.insert(name.clone()) {
                continue;
            }
            *files += 1;
            if let Some(Identity {
                icon: Some(icon),
                wm_class,
                program,
                hidden_from_menus,
            }) = desktop::identity(&path)
            {
                self.apps.push(App {
                    name,
                    icon: icon.into(),
                    wm_class: wm_class.map(|c| c.to_lowercase()),
                    program: program.map(|p| p.to_lowercase()),
                    hidden_from_menus,
                });
            }
        }
    }

    /// The icon for an application id in lower case.
    fn find(&self, id: &str) -> Option<Rc<str>> {
        let by = |matches: &dyn Fn(&App) -> bool| {
            self.apps
                .iter()
                .find(|a| matches(a))
                .map(|a| Rc::clone(&a.icon))
        };
        by(&|a| a.name == id)
            .or_else(|| by(&|a| a.wm_class.as_deref() == Some(id)))
            .or_else(|| by(&|a| last_segment(&a.name) == Some(id)))
            .or_else(|| last_segment(id).and_then(|last| by(&|a| a.name == last)))
            // Last, the program that is started: VS Code's windows say `code`.
            .or_else(|| by(&|a| !a.hidden_from_menus && a.program.as_deref() == Some(id)))
            .or_else(|| by(&|a| a.program.as_deref() == Some(id)))
    }

    fn changed(&self) -> bool {
        self.stamps.iter().any(|(dir, then)| modified(dir) != *then)
    }
}

impl Apps {
    pub fn from_env() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute());
        let shares = theme::data_dirs(
            home.as_deref(),
            std::env::var_os("XDG_DATA_HOME"),
            std::env::var_os("XDG_DATA_DIRS"),
        );
        Self::with_dirs(shares.iter().map(|s| s.join("applications")).collect())
    }

    pub fn with_dirs(dirs: Vec<PathBuf>) -> Self {
        Self {
            dirs,
            index: None,
            cache: HashMap::new(),
        }
    }

    /// The icon name for the windows of `app_id`: that of the matching entry, or the id itself
    /// if `has_icon` knows it, or empty, which gives the generic icon.
    pub fn icon(&mut self, app_id: &str, mut has_icon: impl FnMut(&str) -> bool) -> Rc<str> {
        if app_id.is_empty() {
            return "".into();
        }
        let id = app_id.to_lowercase();
        if let Some(icon) = self.cache.get(&id) {
            return Rc::clone(icon);
        }
        let mut index = self.index.take().unwrap_or_else(|| Index::read(&self.dirs));
        let mut found = index.find(&id);
        if found.is_none() && index.changed() {
            index = Index::read(&self.dirs);
            self.cache.clear();
            found = index.find(&id);
        }
        self.index = Some(index);
        if let Some(icon) = found {
            if self.cache.len() >= MAX_CACHED {
                self.cache.clear();
            }
            self.cache.insert(id, Rc::clone(&icon));
            return icon;
        }
        // Not remembered: the application may be installed later.
        [app_id, &id]
            .into_iter()
            .find(|name| has_icon(name))
            .unwrap_or_default()
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::theme::tests::Temp;

    fn entry(temp: &Temp, file: &str, body: &str) {
        temp.write(file, format!("[Desktop Entry]\n{body}"));
    }

    fn icon(apps: &mut Apps, id: &str) -> String {
        apps.icon(id, |name| name == "themed").to_string()
    }

    #[test]
    fn matched_by_file_class_and_segment() {
        let temp = Temp::new("apps");
        entry(&temp, "a/org.example.KeeThing.desktop", "Icon=kee\n");
        entry(
            &temp,
            "a/example-browser.desktop",
            "Icon=example\nStartupWMClass=Example-Browser-Stable\n",
        );
        entry(&temp, "a/plain.desktop", "Icon=plain-a\n");
        entry(&temp, "a/sub/nested.desktop", "Icon=nested\n");
        entry(&temp, "b/plain.desktop", "Icon=plain-b\n");
        entry(&temp, "b/gone.desktop", "Icon=gone\nHidden=true\n");
        temp.write("a/junk.desktop", [0xff, 0xfe, 0]);
        let root = temp.0.clone();
        let mut apps = Apps::with_dirs(vec![root.join("a"), root.join("b"), root.join("none")]);
        for (id, expected) in [
            ("plain", "plain-a"),
            ("PLAIN", "plain-a"),
            ("nested", "nested"),
            ("org.example.keething", "kee"),
            ("keething", "kee"),
            ("example-browser-stable", "example"),
            ("com.other.plain", "plain-a"),
            ("themed", "themed"),
            ("Themed", "themed"),
            ("gone", ""),
            ("example.plain", ""),
            ("", ""),
            ("../../etc", ""),
        ] {
            assert_eq!(icon(&mut apps, id), expected, "{id}");
        }
    }

    #[test]
    fn matched_by_the_program_after_all_else() {
        let temp = Temp::new("apps-exec");
        // as VS Code installs itself
        entry(
            &temp,
            "a/com.microsoft.VSCode.url-handler.desktop",
            "Icon=handler\nNoDisplay=true\nExec=/usr/share/code/code --open-url %U\n",
        );
        entry(
            &temp,
            "a/com.microsoft.VSCode.desktop",
            "Icon=vscode\nStartupWMClass=Code-oss\nExec=/usr/share/code/code %F\n",
        );
        entry(
            &temp,
            "a/wrapped.desktop",
            "Icon=w\nExec=env A=1 \"/opt/x y/Tool\" %f\n",
        );
        entry(
            &temp,
            "a/script.desktop",
            "Icon=s\nExec=python3 /usr/share/x.py\n",
        );
        entry(&temp, "a/shell.desktop", "Icon=sh\nExec=sh -c \"thing\"\n");
        entry(
            &temp,
            "a/top.desktop",
            "Icon=top\nTerminal=true\nExec=htop\n",
        );
        entry(
            &temp,
            "a/helper.desktop",
            "Icon=helper\nNoDisplay=true\nExec=only\n",
        );
        entry(&temp, "a/bad.desktop", "Icon=bad\nExec=\"open\n");
        entry(&temp, "a/zed.desktop", "Icon=own-name\nExec=other\n");
        entry(&temp, "a/first.desktop", "Icon=first\nExec=zed\n");
        let mut apps = Apps::with_dirs(vec![temp.0.join("a")]);
        for (id, expected) in [
            ("code", "vscode"),
            ("Code", "vscode"),
            ("code-oss", "vscode"),
            ("tool", "w"),
            ("only", "helper"),
            // the file's name before the program
            ("zed", "own-name"),
            ("python3", ""),
            ("sh", ""),
            ("env", ""),
            ("htop", ""),
            ("open", ""),
        ] {
            assert_eq!(icon(&mut apps, id), expected, "{id}");
        }
    }

    #[test]
    fn an_application_installed_later_is_found() {
        let temp = Temp::new("apps-later");
        entry(&temp, "a/first.desktop", "Icon=first\n");
        let root = temp.0.clone();
        let mut apps = Apps::with_dirs(vec![root.join("a"), root.join("b")]);
        assert_eq!(icon(&mut apps, "first"), "first");
        assert_eq!(icon(&mut apps, "second"), "");
        // into a directory that did not exist
        entry(&temp, "b/second.desktop", "Icon=second\n");
        assert_eq!(icon(&mut apps, "second"), "second");
    }
}
