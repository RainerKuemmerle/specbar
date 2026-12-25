//! An icon in the directory that an item names with `IconThemePath`. The path comes from the
//! application: the search is bounded and only finds PNG and SVG files by the icon's name, which
//! `icons` reads with its own limits.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAX_DEPTH: usize = 4;
const MAX_ENTRIES: usize = 4000;
const SCALABLE: u32 = u32::MAX;
/// How long a name without a file is not looked for again: it may be written any time.
const ABSENT: Duration = Duration::from_secs(2);
/// The same for the icon theme, which takes thousands of looks and seldom changes.
const NOT_IN_THEME: Duration = Duration::from_secs(60);

/// Directory, name and size.
type Key = (String, String, u32);

/// What was found for the items shown, so that a change of something else, such as a title, does
/// not search their directories again.
#[derive(Default)]
pub struct Found {
    now: HashMap<Key, (Option<PathBuf>, Instant)>,
    before: HashMap<Key, (Option<PathBuf>, Instant)>,
    /// Whether the theme has an icon of this name.
    theme_now: HashMap<String, (bool, Instant)>,
    theme_before: HashMap<String, (bool, Instant)>,
}

impl Found {
    /// Begins a round over all items. What the last one did not ask for is forgotten.
    pub fn round(&mut self) {
        self.before = std::mem::take(&mut self.now);
        self.theme_before = std::mem::take(&mut self.theme_now);
    }

    /// Whether the theme has `name`, as `look` says or said before.
    pub fn in_theme(&mut self, name: &str, look: impl FnOnce(&str) -> bool) -> bool {
        let known = self.theme_now.get(name).copied();
        let known = known.or_else(|| self.theme_before.remove(name));
        let known = known.filter(|(has, at)| *has || at.elapsed() < NOT_IN_THEME);
        let entry = known.unwrap_or_else(|| (look(name), Instant::now()));
        self.theme_now.insert(name.to_owned(), entry);
        entry.0
    }

    /// As [`find`], or what it gave before.
    pub fn find(&mut self, root: &str, name: &str, px: u32) -> Option<PathBuf> {
        if root.is_empty() {
            return None;
        }
        let key = (root.to_owned(), name.to_owned(), px);
        let known = self.now.get(&key).cloned();
        let known = known.or_else(|| self.before.remove(&key));
        let known = known.filter(|(path, at)| match path {
            Some(path) => path.is_file(),
            None => at.elapsed() < ABSENT,
        });
        let entry = known.unwrap_or_else(|| (find(root, name, px), Instant::now()));
        let path = entry.0.clone();
        self.now.insert(key, entry);
        path
    }
}

/// The size a directory holds, from names such as `24x24`, `48` or `scalable`.
fn size_of(directory: &str) -> Option<u32> {
    if directory == "scalable" {
        return Some(SCALABLE);
    }
    directory
        .split_once('x')
        .map_or(directory, |(width, _)| width)
        .parse()
        .ok()
}

/// The file for `name` below `root` that suits `px` best: a scalable one, else the smallest that
/// is large enough, else the largest.
pub fn find(root: &str, name: &str, px: u32) -> Option<PathBuf> {
    let root = Path::new(root);
    if !root.is_absolute() || name.is_empty() || name.contains('/') || name.len() > 255 {
        return None;
    }
    let files = [format!("{name}.svg"), format!("{name}.png")];
    let rank = |size: u32| {
        if size >= px {
            (0, size.saturating_sub(px))
        } else {
            (1, px - size)
        }
    };
    let mut best: Option<((u8, u32), PathBuf)> = None;
    let mut seen = 0;
    let mut directories = vec![(root.to_owned(), 0, None)];
    while let Some((directory, depth, size)) = directories.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MAX_ENTRIES {
                return best.map(|(_, path)| path);
            }
            let file_name = entry.file_name();
            let Some(file_name) = file_name.to_str() else {
                continue;
            };
            // Links to directories are not followed, so there are no cycles.
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                if depth < MAX_DEPTH {
                    let size = size_of(file_name).or(size);
                    directories.push((entry.path(), depth + 1, size));
                }
                continue;
            }
            if !files.iter().any(|f| f == file_name) {
                continue;
            }
            let size = if file_name.ends_with(".svg") {
                SCALABLE
            } else {
                // A file straight in the given directory is what the application meant.
                size.unwrap_or(px)
            };
            let key = if size == SCALABLE { (0, 0) } else { rank(size) };
            let path = entry.path();
            if best.as_ref().is_none_or(|(k, p)| (key, &path) < (*k, p)) {
                best = Some((key, path));
            }
        }
    }
    best.map(|(_, path)| path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::theme::tests::Temp;

    #[test]
    fn what_was_found_is_kept_while_it_is_there_and_asked_for() {
        let temp = Temp::new("found");
        let small = temp.write("16x16/a.png", "x");
        let root = small.parent().unwrap().parent().unwrap();
        let root = root.to_str().unwrap();
        let mut found = Found::default();
        found.round();
        assert_eq!(found.find(root, "a", 24), Some(small.clone()));
        assert_eq!(found.find(root, "b", 24), None);
        // A better one is not searched for, nor what was not there a moment ago.
        let large = temp.write("24x24/a.png", "x");
        temp.write("24x24/b.png", "x");
        found.round();
        assert_eq!(found.find(root, "a", 24), Some(small.clone()));
        assert_eq!(found.find(root, "b", 24), None);
        assert_eq!(found.now.len(), 2);
        // Gone, or not asked for in a whole round.
        std::fs::remove_file(&small).unwrap();
        found.round();
        assert_eq!(found.find(root, "a", 24), Some(large));
        found.round();
        found.round();
        assert!(found.find(root, "b", 24).is_some());
        assert_eq!(found.now.len(), 1);
    }

    #[test]
    fn the_theme_is_asked_once_for_a_name_while_it_is_shown() {
        let mut found = Found::default();
        let asked = std::cell::Cell::new(0);
        let look = |name: &str| {
            asked.set(asked.get() + 1);
            name == "there"
        };
        for _ in 0..5 {
            found.round();
            assert!(found.in_theme("there", look));
            assert!(!found.in_theme("missing", look));
            assert!(!found.in_theme("missing", look));
        }
        assert_eq!(asked.get(), 2);
        found.round();
        found.round();
        assert!(!found.in_theme("missing", look));
        assert_eq!(asked.get(), 3);
    }

    #[test]
    fn finds_the_best_size_and_nothing_outside() {
        let temp = Temp::new("themed");
        for file in [
            "flat/a.png",
            "tree/hicolor/16x16/apps/a.png",
            "tree/hicolor/32x32/apps/a.png",
            "tree/hicolor/128x128/apps/a.png",
            "deep/1/2/3/4/5/a.png",
        ] {
            temp.write(file, "x");
        }
        let root = temp.write("marker", "x");
        let root = root.parent().unwrap();
        let find = |dir: &str, px| {
            let found = find(root.join(dir).to_str().unwrap(), "a", px)?;
            Some(
                found
                    .strip_prefix(root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_owned(),
            )
        };
        assert_eq!(find("flat", 24).unwrap(), "flat/a.png");
        assert_eq!(find("tree", 24).unwrap(), "tree/hicolor/32x32/apps/a.png");
        assert_eq!(
            find("tree", 256).unwrap(),
            "tree/hicolor/128x128/apps/a.png"
        );
        assert_eq!(find("deep", 24), None);
        assert_eq!(find("missing", 24), None);
        for (dir, name) in [("relative", "a"), ("/", ""), ("/tmp", "../a")] {
            assert_eq!(super::find(dir, name, 24), None);
        }
    }
}
