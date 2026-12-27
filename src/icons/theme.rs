//! Icon lookup: <https://specifications.freedesktop.org/icon-theme-spec/latest/>.
//!
//! One difference: without a file of the wanted size, a larger one is preferred over a smaller
//! one that would be closer, as it scales better.

use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

/// Larger index files and longer lists than these are not believed.
const MAX_INDEX: u64 = 1 << 20;
const MAX_DIRS: usize = 1000;
const MAX_THEMES: usize = 16;

/// How long it is believed which directories there are. A new one is seen after this.
const DIRECTORIES: Duration = Duration::from_secs(60);

/// What can be decoded, in order of preference.
const EXTENSIONS: [&str; 2] = ["png", "svg"];

/// Where icons live.
#[derive(Clone, Debug, Default)]
pub struct Dirs {
    /// Directories of themes, which may also hold loose icons.
    pub icons: Vec<PathBuf>,
    pub pixmaps: Vec<PathBuf>,
}

impl Dirs {
    pub fn from_env() -> Self {
        Self::new(
            std::env::var_os("HOME"),
            std::env::var_os("XDG_DATA_HOME"),
            std::env::var_os("XDG_DATA_DIRS"),
        )
    }

    fn new(home: Option<OsString>, data_home: Option<OsString>, data: Option<OsString>) -> Self {
        let home = home.map(PathBuf::from).filter(|p| p.is_absolute());
        let shares = data_dirs(home.as_deref(), data_home, data);

        let mut icons: Vec<PathBuf> = home.iter().map(|h| h.join(".icons")).collect();
        icons.extend(shares.iter().map(|s| s.join("icons")));
        let mut pixmaps: Vec<PathBuf> = shares.iter().map(|s| s.join("pixmaps")).collect();
        if !pixmaps.iter().any(|p| p == Path::new("/usr/share/pixmaps")) {
            pixmaps.push("/usr/share/pixmaps".into());
        }
        Self { icons, pixmaps }
    }
}

/// The XDG data directories, best first, each once.
pub fn data_dirs(
    home: Option<&Path>,
    data_home: Option<OsString>,
    data: Option<OsString>,
) -> Vec<PathBuf> {
    let absolute = |p: &PathBuf| p.is_absolute();
    let data_home = data_home
        .map(PathBuf::from)
        .filter(absolute)
        .or_else(|| home.map(|h| h.join(".local/share")));
    let data = data
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut shares: Vec<PathBuf> = data_home.into_iter().collect();
    shares.extend(std::env::split_paths(&data).filter(absolute));
    // Not in every session's XDG_DATA_DIRS.
    shares.extend(home.map(|h| h.join(".nix-profile/share")));
    let mut seen = HashSet::new();
    shares.retain(|s| seen.insert(s.clone()));
    shares
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Fixed,
    Scalable,
    Threshold,
}

/// A directory of a theme, with its sizes in device pixels.
struct Subdir {
    path: PathBuf,
    size: u32,
    min: u32,
    max: u32,
}

impl Subdir {
    /// How well its icons suit `px`; less is better.
    fn rank(&self, px: u32) -> (u8, u32) {
        let distance = self.size.abs_diff(px);
        if distance == 0 {
            (0, 0)
        } else if (self.min..=self.max).contains(&px) {
            // A scalable range says so itself; a threshold is for a slight rescale.
            let exact = u8::from(self.max - self.min > self.size / 4);
            (1 - exact, if exact == 1 { 0 } else { distance })
        } else if self.size > px {
            (2, distance)
        } else {
            (3, distance)
        }
    }
}

struct Theme {
    name: String,
    subdirs: Vec<Subdir>,
}

/// A theme with all that it inherits from.
pub struct Themes {
    dirs: Dirs,
    chain: Vec<Theme>,
    present: RefCell<Present>,
}

/// Which directories of the chain there are. A theme names hundreds, each of which may be below
/// every base, and most are not: looking for a file in all of them takes thousands of looks.
#[derive(Default)]
struct Present {
    since: Option<Instant>,
    /// For each theme the numbers of the subdirectory and of the base it is below, in order.
    themes: Vec<Vec<(usize, usize)>>,
}

impl Present {
    fn refresh(&mut self, dirs: &Dirs, chain: &[Theme]) {
        if self.since.is_some_and(|s| s.elapsed() < DIRECTORIES) {
            return;
        }
        self.themes = chain
            .iter()
            .map(|theme| {
                let roots = dirs.icons.iter().map(|base| base.join(&theme.name));
                let roots: Vec<_> = roots.enumerate().filter(|(_, r)| r.is_dir()).collect();
                let mut found = Vec::new();
                for (number, subdir) in theme.subdirs.iter().enumerate() {
                    let there = roots.iter().filter(|(_, r)| r.join(&subdir.path).is_dir());
                    found.extend(there.map(|(base, _)| (number, *base)));
                }
                found
            })
            .collect();
        self.since = Some(Instant::now());
    }
}

/// The end of the name of an icon that takes the colour of the text around it.
const SYMBOLIC: &str = "-symbolic";

/// Whether the file is such an icon.
pub fn is_symbolic(file: &Path) -> bool {
    file.file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.ends_with(SYMBOLIC) || s.ends_with(".symbolic"))
}

/// Some entries name a file where an icon name belongs.
fn stem(name: &str) -> &str {
    [".png", ".svg", ".xpm"]
        .iter()
        .find_map(|e| name.strip_suffix(e))
        .unwrap_or(name)
}

/// A name that is safe as one component of a path.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\0']) && name != "." && name != ".."
}

impl Themes {
    /// Loads `name`, its parents and `hicolor`. Missing themes are skipped.
    pub fn load(dirs: Dirs, name: &str) -> Self {
        let mut chain = Vec::new();
        let mut visited = HashSet::from(["hicolor".to_owned()]);
        let mut pending = vec![name.to_owned()];
        // Depth first, each theme once.
        while let Some(name) = pending.pop() {
            if chain.len() >= MAX_THEMES || !visited.insert(name.clone()) {
                continue;
            }
            if let Some((theme, parents)) = load_theme(&dirs, &name) {
                chain.push(theme);
                pending.extend(parents.into_iter().rev());
            }
        }
        chain.extend(load_theme(&dirs, "hicolor").map(|(theme, _)| theme));
        Self {
            dirs,
            chain,
            present: RefCell::default(),
        }
    }

    /// The file for an icon name or absolute path, best suited to `px` device pixels. A name that
    /// the whole chain does not have may be there as `NAME-symbolic`.
    pub fn find(&self, name: &str, px: u32) -> Option<PathBuf> {
        self.exact(name, px).or_else(|| {
            let named = !name.ends_with(SYMBOLIC) && !Path::new(name).is_absolute();
            named
                .then(|| self.exact(&format!("{}{SYMBOLIC}", stem(name)), px))
                .flatten()
        })
    }

    fn exact(&self, name: &str, px: u32) -> Option<PathBuf> {
        let path = Path::new(name);
        if path.is_absolute() {
            return path.is_file().then(|| path.to_owned());
        }
        let name = stem(name);
        if !plain(name) {
            return None;
        }
        let files = EXTENSIONS.map(|e| format!("{name}.{e}"));
        let in_dir = |dir: PathBuf| files.iter().map(move |f| dir.join(f)).find(|f| f.is_file());
        let mut present = self.present.borrow_mut();
        present.refresh(&self.dirs, &self.chain);
        for (theme, directories) in self.chain.iter().zip(&present.themes) {
            let mut best: Option<((u8, u32), PathBuf)> = None;
            for &(subdir, base) in directories {
                let subdir = &theme.subdirs[subdir];
                let rank = subdir.rank(px);
                // Also of the same directory below an earlier base, which wins.
                if best.as_ref().is_some_and(|(other, _)| *other <= rank) {
                    continue;
                }
                let base = &self.dirs.icons[base];
                if let Some(file) = in_dir(base.join(&theme.name).join(&subdir.path)) {
                    best = Some((rank, file));
                }
            }
            if let Some((_, file)) = best {
                return Some(file);
            }
        }
        self.dirs
            .icons
            .iter()
            .chain(&self.dirs.pixmaps)
            .find_map(|dir| in_dir(dir.clone()))
    }
}

/// Whether there is an icon theme of this name.
pub(crate) fn installed(name: &str) -> bool {
    load_theme(&Dirs::from_env(), name).is_some()
}

/// The theme and the names it inherits from, from the first `index.theme` found.
fn load_theme(dirs: &Dirs, name: &str) -> Option<(Theme, Vec<String>)> {
    if !plain(name) {
        return None;
    }
    let data = dirs
        .icons
        .iter()
        .find_map(|base| crate::file::read(&base.join(name).join("index.theme"), MAX_INDEX).ok())?;
    let (subdirs, parents) = parse_index(&String::from_utf8_lossy(&data));
    let theme = Theme {
        name: name.to_owned(),
        subdirs,
    };
    Some((theme, parents))
}

fn parse_index(text: &str) -> (Vec<Subdir>, Vec<String>) {
    let mut groups: std::collections::HashMap<&str, Vec<(&str, &str)>> = Default::default();
    let mut group = "";
    for line in text.lines() {
        let line = line.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            group = name;
        } else if let Some((key, value)) = line.split_once('=') {
            groups
                .entry(group)
                .or_default()
                .push((key.trim(), value.trim()));
        }
    }
    let value = |group: &str, key: &str| {
        groups
            .get(group)?
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| *v)
    };
    let list = |key: &str| {
        value("Icon Theme", key)
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let subdirs = list("Directories")
        .chain(list("ScaledDirectories"))
        .take(MAX_DIRS)
        .filter_map(|name| {
            let relative = Path::new(name)
                .components()
                .all(|c| matches!(c, Component::Normal(_)));
            let number = |key: &str| {
                value(name, key)
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|v| *v <= 4096)
            };
            let size = number("Size").filter(|_| relative)?;
            let scale = number("Scale").unwrap_or(1).clamp(1, 8);
            let kind = match value(name, "Type") {
                Some("Fixed") => Kind::Fixed,
                Some("Scalable") => Kind::Scalable,
                _ => Kind::Threshold,
            };
            let (min, max) = match kind {
                Kind::Fixed => (size, size),
                Kind::Scalable => (
                    number("MinSize").unwrap_or(size),
                    number("MaxSize").unwrap_or(size),
                ),
                Kind::Threshold => {
                    let threshold = number("Threshold").unwrap_or(2);
                    (size.saturating_sub(threshold), size + threshold)
                }
            };
            Some(Subdir {
                path: name.into(),
                size: size * scale,
                min: min * scale,
                max: max.max(min) * scale,
            })
        })
        .collect();
    let parents = list("Inherits")
        .take(MAX_THEMES)
        .map(str::to_owned)
        .collect();
    (subdirs, parents)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A directory of its own, removed on drop.
    pub(crate) struct Temp(pub PathBuf);

    impl Temp {
        pub(crate) fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("specbar-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        pub(crate) fn write(&self, file: &str, contents: impl AsRef<[u8]>) -> PathBuf {
            let path = self.0.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, contents).unwrap();
            path
        }

        pub(crate) fn dirs(&self) -> Dirs {
            Dirs {
                icons: vec![self.0.join("icons"), self.0.join("more")],
                pixmaps: vec![self.0.join("pixmaps")],
            }
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const HICOLOR: &str = "[Icon Theme]\nDirectories=22x22,24x24,48x48,scalable,../x\n\
        ScaledDirectories=24x24@2\n[22x22]\nSize=22\n[24x24]\nSize=24\n[48x48]\nSize=48\n\
        [scalable]\nSize=128\nMinSize=1\nMaxSize=256\nType=Scalable\n\
        [24x24@2]\nSize=24\nScale=2\n[../x]\nSize=24\n";

    fn find(themes: &Themes, temp: &Temp, name: &str, px: u32) -> Option<String> {
        let found = themes.find(name, px)?;
        Some(
            found
                .strip_prefix(&temp.0)
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned(),
        )
    }

    #[test]
    fn a_new_directory_is_seen_after_a_while_and_a_new_file_at_once() {
        let temp = Temp::new("present");
        temp.write("icons/hicolor/index.theme", HICOLOR);
        temp.write("more/hicolor/24x24/a.png", "x");
        let themes = Themes::load(temp.dirs(), "none");
        let at = |name| find(&themes, &temp, name, 24);
        assert_eq!(at("a").as_deref(), Some("more/hicolor/24x24/a.png"));
        temp.write("more/hicolor/24x24/b.png", "x");
        assert_eq!(at("b").as_deref(), Some("more/hicolor/24x24/b.png"));
        temp.write("icons/hicolor/24x24/a.png", "x");
        assert_eq!(at("a").as_deref(), Some("more/hicolor/24x24/a.png"));
        // As if the time had passed.
        themes.present.borrow_mut().since = None;
        assert_eq!(at("a").as_deref(), Some("icons/hicolor/24x24/a.png"));
    }

    #[test]
    fn the_size_that_fits_wins() {
        let temp = Temp::new("sizes");
        temp.write("icons/hicolor/index.theme", HICOLOR);
        for file in ["22x22/a.png", "24x24/a.png", "48x48/a.png", "24x24@2/a.png"] {
            temp.write(&format!("icons/hicolor/{file}"), "");
        }
        temp.write("icons/hicolor/48x48/b.png", "");
        temp.write("icons/hicolor/scalable/b.svg", "");
        temp.write("icons/hicolor/22x22/c.png", "");
        temp.write("more/hicolor/48x48/c.png", "");
        let themes = Themes::load(temp.dirs(), "none");
        let get = |name, px| find(&themes, &temp, name, px).unwrap();
        assert_eq!(get("a", 24), "icons/hicolor/24x24/a.png");
        assert_eq!(get("a", 22), "icons/hicolor/22x22/a.png");
        assert_eq!(get("a", 48), "icons/hicolor/48x48/a.png");
        // nothing of 30: the next larger one
        assert_eq!(get("a", 30), "icons/hicolor/48x48/a.png");
        assert_eq!(get("a", 100), "icons/hicolor/48x48/a.png");
        // scalable beats a PNG that has to be scaled
        assert_eq!(get("b", 24), "icons/hicolor/scalable/b.svg");
        assert_eq!(get("b", 48), "icons/hicolor/48x48/b.png");
        assert_eq!(get("c", 24), "icons/hicolor/22x22/c.png");
        assert_eq!(get("c", 30), "more/hicolor/48x48/c.png");
        assert_eq!(find(&themes, &temp, "missing", 24), None);
    }

    #[test]
    fn parents_hicolor_and_loose_files() {
        let temp = Temp::new("chain");
        let theme = |inherits: &str| {
            format!("[Icon Theme]\nInherits={inherits}\nDirectories=d\n[d]\nSize=24\n")
        };
        temp.write("icons/top/index.theme", theme("left,right"));
        temp.write("icons/left/index.theme", theme("base,top,hicolor"));
        temp.write("icons/right/index.theme", theme("left,missing"));
        temp.write("more/base/index.theme", theme("top"));
        temp.write("icons/hicolor/index.theme", HICOLOR);
        temp.write("more/base/d/deep.png", "");
        temp.write("icons/right/d/deep.png", "");
        temp.write("icons/right/d/shared.png", "");
        temp.write("icons/hicolor/24x24/shared.png", "");
        temp.write("icons/hicolor/24x24/last.svg", "");
        temp.write("icons/loose.png", "");
        temp.write("pixmaps/pix.png", "");
        temp.write("pixmaps/pix.xpm", "");
        let themes = Themes::load(temp.dirs(), "top");
        let names: Vec<_> = themes.chain.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["top", "left", "base", "right", "hicolor"]);
        let get = |name| find(&themes, &temp, name, 24);
        assert_eq!(get("deep").unwrap(), "more/base/d/deep.png");
        assert_eq!(get("shared").unwrap(), "icons/right/d/shared.png");
        assert_eq!(get("last").unwrap(), "icons/hicolor/24x24/last.svg");
        assert_eq!(get("loose.png").unwrap(), "icons/loose.png");
        assert_eq!(get("pix").unwrap(), "pixmaps/pix.png");
    }

    #[test]
    fn a_symbolic_icon_stands_in_after_the_whole_chain() {
        let temp = Temp::new("symbolic");
        temp.write(
            "icons/top/index.theme",
            "[Icon Theme]\nDirectories=d\n[d]\nSize=24\n",
        );
        temp.write("icons/hicolor/index.theme", HICOLOR);
        for file in [
            "top/d/both-symbolic.svg",
            "top/d/only-symbolic.svg",
            "hicolor/24x24/both.png",
            "hicolor/24x24/asked-symbolic.svg",
        ] {
            temp.write(&format!("icons/{file}"), "");
        }
        temp.write("pixmaps/loose.png", "");
        temp.write("icons/top/d/loose-symbolic.svg", "");
        let themes = Themes::load(temp.dirs(), "top");
        let get = |name| find(&themes, &temp, name, 24);
        assert_eq!(get("both").unwrap(), "icons/hicolor/24x24/both.png");
        assert_eq!(get("only").unwrap(), "icons/top/d/only-symbolic.svg");
        assert_eq!(get("only.png").unwrap(), "icons/top/d/only-symbolic.svg");
        assert_eq!(get("loose").unwrap(), "pixmaps/loose.png");
        assert_eq!(
            get("asked-symbolic").unwrap(),
            "icons/hicolor/24x24/asked-symbolic.svg"
        );
        assert_eq!(get("missing"), None);
        assert!(is_symbolic(Path::new("/a/only-symbolic.svg")));
        assert!(is_symbolic(Path::new("/a/only.symbolic.png")));
        assert!(!is_symbolic(Path::new("/a/symbolic.svg")));
    }

    #[test]
    fn paths_and_hostile_names() {
        let temp = Temp::new("names");
        let icon = temp.write("somewhere/icon.png", "");
        temp.write("pixmaps/x.png", "");
        let themes = Themes::load(temp.dirs(), "../../etc");
        assert_eq!(themes.find(icon.to_str().unwrap(), 24), Some(icon.clone()));
        assert_eq!(themes.find("/nonexistent/icon.png", 24), None);
        for name in ["", "..", "../somewhere/icon", "a/b", "a\0"] {
            assert_eq!(themes.find(name, 24), None, "{name:?}");
        }
        temp.write("icons/bad/index.theme", [0xff, b'[', 0, b'\n', b'=']);
        assert!(Themes::load(temp.dirs(), "bad").find("y", 24).is_none());
    }

    #[test]
    fn base_directories_from_the_environment() {
        let dirs = Dirs::new(
            Some("/home/u".into()),
            None,
            Some("/a:relative:/usr/share:/a".into()),
        );
        let icons: Vec<_> = dirs.icons.iter().map(|p| p.to_str().unwrap()).collect();
        assert_eq!(
            icons,
            [
                "/home/u/.icons",
                "/home/u/.local/share/icons",
                "/a/icons",
                "/usr/share/icons",
                "/home/u/.nix-profile/share/icons",
            ]
        );
        assert!(dirs.pixmaps.contains(&"/usr/share/pixmaps".into()));
        let dirs = Dirs::new(None, None, None);
        assert_eq!(dirs.icons.len(), 2);
    }
}
