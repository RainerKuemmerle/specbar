//! The application menu, apart from Wayland: the installed applications, their categories and the
//! search, as trees of the entries that a tray menu is made of.

use std::collections::HashSet;
use std::path::PathBuf;

use crate::desktop::{self, Entry as Application, Found, Listed, MAX_FILES, Reader};
use crate::i18n::{Key, Words};
use crate::icons::theme;
use crate::tray::menu::Entry;

/// Matches that a search lists.
pub const MAX_MATCHES: usize = 200;
/// The icon of an application that names none.
const FALLBACK_ICON: &str = "application-x-executable";
/// The first id of a category and of a command of the session; applications start at 1.
const CATEGORY_ID: i32 = 10_000;
const SESSION_ID: i32 = 20_000;

/// The categories as they stand in the menu: label, the icons that would do, best first, and
/// the `Categories` of the files that belong to it.
type Category = (
    &'static str,
    Key,
    &'static [&'static str],
    &'static [&'static str],
);

const CATEGORIES: [Category; 12] = [
    (
        "Accessories",
        Key::Accessories,
        &["applications-accessories", "applications-utilities"],
        &["Utility"],
    ),
    (
        "Development",
        Key::Development,
        &["applications-development", "applications-engineering"],
        &["Development"],
    ),
    (
        "Education",
        Key::Education,
        &["applications-education", "accessories-dictionary"],
        &["Education"],
    ),
    ("Games", Key::Games, &["applications-games"], &["Game"]),
    (
        "Graphics",
        Key::Graphics,
        &["applications-graphics"],
        &["Graphics"],
    ),
    (
        "Internet",
        Key::Internet,
        &["applications-internet", "web-browser"],
        &["Network"],
    ),
    (
        "Multimedia",
        Key::Multimedia,
        &["applications-multimedia"],
        &["AudioVideo", "Audio", "Video"],
    ),
    (
        "Office",
        Key::Office,
        &["applications-office", "x-office-document"],
        &["Office"],
    ),
    (
        "Science",
        Key::Science,
        &["applications-science"],
        &["Science"],
    ),
    (
        "Settings",
        Key::Settings,
        &["preferences-system"],
        &["Settings"],
    ),
    ("System", Key::System, &["applications-system"], &["System"]),
    (
        "Other",
        Key::Other,
        &["applications-other", "application-x-executable"],
        &[],
    ),
];

/// Of an application with several main categories, the first of these counts.
const PRECEDENCE: [&str; 11] = [
    "Settings",
    "Games",
    "Development",
    "Education",
    "Science",
    "Graphics",
    "Multimedia",
    "Internet",
    "Office",
    "System",
    "Accessories",
];

/// What the session can be asked for, in the order of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    LogOut,
    Suspend,
    Restart,
    ShutDown,
}

impl Session {
    pub const ALL: [Self; 5] = [
        Self::Lock,
        Self::LogOut,
        Self::Suspend,
        Self::Restart,
        Self::ShutDown,
    ];

    /// The label and the icons that would do.
    fn face(self) -> (Key, &'static [&'static str]) {
        match self {
            Self::Lock => (Key::Lock, &["system-lock-screen"]),
            Self::LogOut => (Key::LogOut, &["system-log-out"]),
            Self::Suspend => (Key::Suspend, &["system-suspend", "weather-clear-night"]),
            Self::Restart => (Key::Restart, &["system-reboot"]),
            Self::ShutDown => (Key::ShutDown, &["system-shutdown"]),
        }
    }
}

/// What an entry that was clicked stands for.
#[derive(Debug, PartialEq)]
pub enum Choice<'a> {
    Start(&'a Application),
    Session(Session),
}

struct App {
    listed: Listed,
    category: usize,
    /// The name, and all that is searched, in lower case.
    name: String,
    text: String,
}

/// The installed applications, by name.
#[derive(Default)]
pub struct Apps {
    apps: Vec<App>,
}

/// The `applications` directories of the environment, best first.
pub fn directories() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    theme::data_dirs(
        home.as_deref(),
        std::env::var_os("XDG_DATA_HOME"),
        std::env::var_os("XDG_DATA_DIRS"),
    )
    .iter()
    .map(|share| share.join("applications"))
    .collect()
}

/// A label as it is sorted: without case, and an accented letter as its plain one.
fn sort_key(label: &str) -> String {
    label
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'î' => 'i',
            'ó' | 'ô' | 'ö' => 'o',
            'ú' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

fn category(categories: &str) -> usize {
    let other = CATEGORIES.len() - 1;
    PRECEDENCE
        .iter()
        .filter_map(|label| CATEGORIES.iter().position(|c| c.0 == *label))
        .find(|i| {
            categories
                .split(';')
                .any(|name| CATEGORIES[*i].3.contains(&name))
        })
        .unwrap_or(other)
}

impl Apps {
    /// Reads all of them. Returns also the directories looked at, to be watched; of files with
    /// one id the first directory's counts, whatever it says.
    pub fn read(dirs: &[PathBuf], reader: &Reader) -> (Self, Vec<PathBuf>) {
        let mut apps = Vec::new();
        let mut seen = HashSet::new();
        let mut watched = Vec::new();
        for dir in dirs {
            desktop::walk(dir, &mut |found| match found {
                Found::Dir(dir) => watched.push(dir.to_owned()),
                Found::File { path, id } => {
                    if seen.len() >= MAX_FILES || !seen.insert(id.to_owned()) {
                        return;
                    }
                    let Some(listed) = reader.listed(path) else {
                        return;
                    };
                    let name = listed.entry.name.to_lowercase();
                    let text = format!(
                        "{name}\n{}\n{}",
                        listed.generic.to_lowercase(),
                        listed.keywords.to_lowercase()
                    );
                    apps.push(App {
                        category: category(&listed.categories),
                        listed,
                        name,
                        text,
                    });
                }
            });
        }
        apps.sort_by(|a, b| a.name.cmp(&b.name));
        (Self { apps }, watched)
    }

    pub fn len(&self) -> usize {
        self.apps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.apps.is_empty()
    }

    fn entry(&self, index: usize) -> Entry {
        let entry = &self.apps[index].listed.entry;
        Entry {
            id: i32::try_from(index + 1).unwrap_or(0),
            label: entry.name.clone(),
            enabled: true,
            icon_name: entry
                .icon
                .clone()
                .unwrap_or_else(|| FALLBACK_ICON.to_owned()),
            ..Entry::default()
        }
    }

    /// The first level: the categories that are not empty, and the commands of `session`.
    /// `icon` picks the name of each of theirs from those that would do.
    pub fn tree(
        &self,
        session: &[Session],
        words: &Words,
        mut icon: impl FnMut(&[&str]) -> String,
    ) -> Entry {
        let mut root = Entry::default();
        // By the name shown, the rest last. In English that is the order of the list.
        let mut order: Vec<usize> = (0..CATEGORIES.len()).collect();
        order[..CATEGORIES.len() - 1]
            .sort_by_cached_key(|i| sort_key(words.text(CATEGORIES[*i].1)));
        for index in order {
            let (_, label, icons, _) = &CATEGORIES[index];
            let children: Vec<Entry> = (0..self.apps.len())
                .filter(|i| self.apps[*i].category == index)
                .map(|i| self.entry(i))
                .collect();
            if children.is_empty() {
                continue;
            }
            root.children.push(Entry {
                id: CATEGORY_ID + index as i32,
                label: words.text(*label).to_owned(),
                enabled: true,
                icon_name: icon(icons),
                submenu: true,
                children,
                ..Entry::default()
            });
        }
        if root.children.is_empty() {
            root.children.push(note(words.text(Key::MenuNoApps)));
        }
        if !session.is_empty() {
            root.children.push(Entry {
                separator: true,
                ..Entry::default()
            });
        }
        for which in session {
            let (label, icons) = which.face();
            root.children.push(Entry {
                id: SESSION_ID + *which as i32,
                label: words.text(label).to_owned(),
                enabled: true,
                icon_name: icon(icons),
                ..Entry::default()
            });
        }
        root
    }

    /// The first level while `query` is typed: the applications that have every word of it in
    /// their name, generic name or keywords, those whose name starts with it first.
    pub fn search(&self, query: &str, words: &Words) -> Entry {
        let query = query.to_lowercase();
        let typed: Vec<&str> = query.split_whitespace().collect();
        let query = typed.join(" ");
        let rank = |app: &App| {
            let first = typed.first()?;
            if !typed.iter().all(|word| app.text.contains(word)) {
                return None;
            }
            Some(if app.name.starts_with(&query) {
                0
            } else if app
                .name
                .split(|c: char| !c.is_alphanumeric())
                .any(|part| part.starts_with(first))
            {
                1
            } else if typed.iter().all(|word| app.name.contains(word)) {
                2
            } else {
                3
            })
        };
        let mut matches: Vec<(u8, usize)> = self
            .apps
            .iter()
            .enumerate()
            .filter_map(|(i, app)| Some((rank(app)?, i)))
            .collect();
        matches.sort_unstable();
        let mut children: Vec<Entry> = matches
            .iter()
            .take(MAX_MATCHES)
            .map(|(_, i)| self.entry(*i))
            .collect();
        if children.is_empty() {
            children.push(note(words.text(Key::MenuNoMatches)));
        }
        Entry {
            children,
            ..Entry::default()
        }
    }

    /// What the entry `id` of a tree stands for.
    pub fn choice(&self, id: i32) -> Option<Choice<'_>> {
        if let Some(which) = id
            .checked_sub(SESSION_ID)
            .and_then(|i| Session::ALL.get(usize::try_from(i).ok()?))
        {
            return Some(Choice::Session(*which));
        }
        let app = self.apps.get(usize::try_from(id).ok()?.checked_sub(1)?)?;
        Some(Choice::Start(&app.listed.entry))
    }
}

/// A line that says something and cannot be chosen.
fn note(text: &str) -> Entry {
    Entry {
        label: text.to_owned(),
        ..Entry::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::theme::tests::Temp;

    fn write(temp: &Temp, file: &str, name: &str, more: &str) {
        temp.write(
            file,
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec=x\n{more}"),
        );
    }

    fn read(temp: &Temp) -> Apps {
        let dirs = ["home", "system", "none"].map(|d| temp.0.join(d));
        Apps::read(&dirs, &Reader::default()).0
    }

    fn first(names: &[&str]) -> String {
        names[0].to_owned()
    }

    fn labels(entry: &Entry) -> Vec<&str> {
        entry.children.iter().map(|e| e.label.as_str()).collect()
    }

    #[test]
    fn categories_overrides_and_session_entries() {
        let temp = Temp::new("appmenu");
        write(&temp, "system/b.desktop", "beta", "Categories=Utility;\n");
        write(
            &temp,
            "system/a.desktop",
            "Alpha",
            "Categories=GTK;Utility;\n",
        );
        write(
            &temp,
            "system/g.desktop",
            "Game",
            "Categories=Network;Game;\n",
        );
        write(&temp, "system/o.desktop", "Odd", "Categories=Nothing;\n");
        write(&temp, "system/s.desktop", "Shadowed", "");
        write(&temp, "system/h.desktop", "Hidden later", "");
        write(
            &temp,
            "system/k/n.desktop",
            "Nested",
            "Categories=Settings;System;\n",
        );
        write(&temp, "home/s.desktop", "Own", "Categories=Office;\n");
        // Broken or hidden, it still takes the place of the other.
        temp.write("home/h.desktop", "nonsense");
        temp.write("system/junk.desktop", [0xff, 0, 0xfe]);
        let apps = read(&temp);
        assert_eq!(apps.len(), 6);
        let tree = apps.tree(
            &[Session::Lock, Session::ShutDown],
            &Words::english(),
            first,
        );
        assert_eq!(
            labels(&tree),
            [
                "Accessories",
                "Games",
                "Office",
                "Settings",
                "Other",
                "",
                "Lock",
                "Shut down"
            ]
        );
        assert_eq!(labels(&tree.children[0]), ["Alpha", "beta"]);
        assert_eq!(labels(&tree.children[2]), ["Own"]);
        let game = &tree.children[1].children[0];
        let Some(Choice::Start(application)) = apps.choice(game.id) else {
            panic!();
        };
        assert_eq!(application.name, "Game");
        assert_eq!(game.icon_name, FALLBACK_ICON);
        assert_eq!(
            apps.choice(tree.children[7].id),
            Some(Choice::Session(Session::ShutDown))
        );
        assert_eq!(apps.choice(tree.children[0].id), None);
        assert_eq!(apps.choice(0), None);
    }

    #[test]
    fn categories_are_sorted_by_their_name_in_the_language() {
        let temp = Temp::new("sorted");
        for (n, category) in ["Utility", "Game", "Education", "Office", "Nothing"]
            .iter()
            .enumerate()
        {
            write(
                &temp,
                &format!("system/{n}.desktop"),
                category,
                &format!("Categories={category};\n"),
            );
        }
        let apps = read(&temp);
        let french = Words::choose("fr", |_| None);
        let tree = apps.tree(&[Session::ShutDown], &french, first);
        assert_eq!(
            labels(&tree),
            [
                "Accessoires",
                "Bureautique",
                "Éducation",
                "Jeux",
                "Autres",
                "",
                "Éteindre"
            ]
        );
        // What is chosen does not depend on the order.
        let office = &tree.children[1];
        assert_eq!(office.children[0].label, "Office");
        assert_eq!(
            labels(&apps.search("nothing at all", &french)),
            ["Aucun résultat"]
        );
    }

    #[test]
    fn nothing_installed_says_so() {
        let tree = Apps::default().tree(&[], &Words::english(), first);
        assert_eq!(labels(&tree), ["No applications found"]);
        assert!(!tree.children[0].enabled);
    }

    #[test]
    fn search_is_by_name_generic_name_and_keywords() {
        let temp = Temp::new("search");
        write(&temp, "system/1.desktop", "Text Editor", "");
        write(&temp, "system/2.desktop", "Editor of Pictures", "");
        write(&temp, "system/3.desktop", "Meditor", "");
        write(&temp, "system/4.desktop", "Pad", "GenericName=Editor\n");
        write(&temp, "system/5.desktop", "Zed", "Keywords=write;EDIT;\n");
        write(&temp, "system/6.desktop", "Calc", "");
        let apps = read(&temp);
        assert_eq!(
            labels(&apps.search("edit", &Words::english())),
            ["Editor of Pictures", "Text Editor", "Meditor", "Pad", "Zed"]
        );
        assert_eq!(
            labels(&apps.search(" TEXT  ed ", &Words::english())),
            ["Text Editor"]
        );
        assert_eq!(
            labels(&apps.search("pictures editor", &Words::english())),
            ["Editor of Pictures"]
        );
        assert_eq!(
            labels(&apps.search("nothing", &Words::english())),
            ["No matches"]
        );
        assert_eq!(
            labels(&apps.search("  ", &Words::english())),
            ["No matches"]
        );
    }

    #[test]
    fn a_search_lists_no_more_than_the_bound() {
        let temp = Temp::new("many");
        for i in 0..MAX_MATCHES + 5 {
            write(
                &temp,
                &format!("system/{i}.desktop"),
                &format!("app {i}"),
                "",
            );
        }
        assert_eq!(
            read(&temp).search("app", &Words::english()).children.len(),
            MAX_MATCHES
        );
    }
}
