//! An icon in the directory that an item names with `IconThemePath`. The path comes from the
//! application: the search is bounded and only finds PNG and SVG files by the icon's name, which
//! `icons` reads with its own limits.

use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 4;
const MAX_ENTRIES: usize = 4000;
const SCALABLE: u32 = u32::MAX;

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
