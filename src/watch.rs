//! Tells when what some paths name may have changed: written, replaced, removed, created, or a
//! symbolic link on the way swapped; and, for whole directories, when anything in them may have.
//! Nothing is polled: inotify watches the directories that decide what a path means, and a change
//! is told once it has settled.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::future::Future;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use rustix::fs::inotify::{self, ReadFlags, WatchFlags};
use rustix::io::Errno;
use zruntime::{AsyncIo, Runtime, Shared};

/// After a write or a rename, so that a save in several steps is read once.
const SETTLE: Duration = Duration::from_millis(100);
/// After a removal: what replaces the file may still be on its way.
const REPLACING: Duration = Duration::from_secs(1);
/// After a file appears empty: its writer closes it, which ends the wait.
const WRITING: Duration = Duration::from_secs(2);
/// Symbolic links followed in one path, as the kernel does.
const MAX_LINKS: usize = 40;

/// The names that matter in each directory to watch, to know what `path` leads to: every
/// symbolic link on the way, the file itself, or the first part that is missing. `seen` is told
/// of each directory before its name is looked up again, so that no change falls between.
fn walk(path: &Path, mut seen: impl FnMut(&Path, &OsString)) {
    let mut rest: Vec<OsString> = path
        .components()
        .rev()
        .map(|part| part.as_os_str().to_owned())
        .collect();
    let mut at = PathBuf::new();
    let mut links = 0;
    while let Some(part) = rest.pop() {
        match Path::new(&part).components().next() {
            Some(Component::RootDir) => {
                at = PathBuf::from("/");
                continue;
            }
            Some(Component::CurDir) | None => continue,
            Some(Component::ParentDir) => {
                at.pop();
                continue;
            }
            _ => {}
        }
        let next = at.join(&part);
        let kind = |next: &Path| std::fs::symlink_metadata(next).map(|m| m.file_type());
        // A plain directory on the way needs no watch.
        if !rest.is_empty() && kind(&next).is_ok_and(|k| k.is_dir()) {
            at = next;
            continue;
        }
        seen(&at, &part);
        match kind(&next) {
            Ok(k) if k.is_symlink() => {
                links += 1;
                let Ok(target) = std::fs::read_link(&next) else {
                    return;
                };
                if links > MAX_LINKS {
                    return;
                }
                rest.extend(
                    target
                        .components()
                        .rev()
                        .map(|part| part.as_os_str().to_owned()),
                );
            }
            // It appeared since the first look.
            Ok(k) if k.is_dir() && !rest.is_empty() => at = next,
            _ => return,
        }
    }
}

struct Watched {
    path: PathBuf,
    names: Vec<OsString>,
    /// Every name counts.
    all: bool,
}

struct Watches {
    inotify: AsyncIo<OwnedFd, Shared>,
    /// By watch descriptor.
    dirs: HashMap<i32, Watched>,
}

impl Watches {
    fn new(
        runtime: &Runtime<Shared>,
        paths: &[PathBuf],
        whole: &[PathBuf],
        said: &mut bool,
    ) -> io::Result<Self> {
        let inotify =
            inotify::init(inotify::CreateFlags::NONBLOCK | inotify::CreateFlags::CLOEXEC)?;
        let flags = WatchFlags::CREATE
            | WatchFlags::DELETE
            | WatchFlags::MOVED_FROM
            | WatchFlags::MOVED_TO
            | WatchFlags::CLOSE_WRITE
            | WatchFlags::ATTRIB
            | WatchFlags::DELETE_SELF
            | WatchFlags::MOVE_SELF;
        let mut dirs: HashMap<i32, Watched> = HashMap::new();
        // The name that matters in `dir`, or with `None` every one.
        let mut add = |dir: &Path, name: Option<&OsString>| {
            let dir = if dir.as_os_str().is_empty() {
                Path::new(".")
            } else {
                dir
            };
            match inotify::add_watch(&inotify, dir, flags) {
                Ok(watch) => {
                    let watched = dirs.entry(watch).or_insert_with(|| Watched {
                        path: dir.to_owned(),
                        names: Vec::new(),
                        all: false,
                    });
                    match name {
                        Some(name) if !watched.names.contains(name) => {
                            watched.names.push(name.clone());
                        }
                        Some(_) => {}
                        None => watched.all = true,
                    }
                }
                Err(e) if !std::mem::replace(said, true) => {
                    eprintln!("specbar: cannot watch {}: {e}", dir.display());
                }
                Err(_) => {}
            }
        };
        for path in paths.iter().chain(whole) {
            walk(path, |dir, name| add(dir, Some(name)));
        }
        // A missing one is covered by the walk above, until it appears.
        for dir in whole.iter().filter(|d| d.is_dir()) {
            add(dir, None);
        }
        Ok(Self {
            inotify: AsyncIo::new(runtime, inotify)?,
            dirs,
        })
    }

    /// Ready with the wait that the events read ask for, if any of them matters.
    fn poll(&self, cx: &mut Context<'_>) -> Poll<io::Result<Option<Wait>>> {
        self.inotify.poll_read_with(cx, |inotify| {
            let mut buffer = [MaybeUninit::uninit(); 4096];
            let mut reader = inotify::Reader::new(inotify, &mut buffer);
            let mut wait = None;
            let mut any = false;
            // Drain the queue, which ends with `AGAIN`.
            loop {
                let event = match reader.next() {
                    Ok(event) => event,
                    Err(Errno::AGAIN) if any => return Ok(wait),
                    Err(e) => return Err(e.into()),
                };
                any = true;
                let kind = event.events();
                if kind.contains(ReadFlags::QUEUE_OVERFLOW) {
                    wait = Some(Wait::For(SETTLE));
                    continue;
                }
                let Some(dir) = self.dirs.get(&event.wd()) else {
                    continue;
                };
                if kind.intersects(ReadFlags::DELETE_SELF | ReadFlags::MOVE_SELF) {
                    wait = Some(Wait::For(REPLACING));
                    continue;
                }
                let Some(name) = event.file_name().map(|n| n.to_bytes()) else {
                    continue;
                };
                if !dir.all && !dir.names.iter().any(|n| n.as_bytes() == name) {
                    continue;
                }
                let name = OsStr::from_bytes(name);
                wait = Some(
                    if kind.intersects(ReadFlags::DELETE | ReadFlags::MOVED_FROM) {
                        Wait::For(REPLACING)
                    } else if kind.contains(ReadFlags::CREATE)
                        && std::fs::symlink_metadata(dir.path.join(name)).is_ok_and(|m| m.is_file())
                    {
                        Wait::For(WRITING)
                    } else if kind.contains(ReadFlags::ATTRIB) {
                        // Editors set permissions while they still write.
                        wait.unwrap_or(Wait::Unchanged)
                    } else {
                        Wait::For(SETTLE)
                    },
                );
            }
        })
    }
}

#[derive(Clone, Copy)]
enum Wait {
    For(Duration),
    /// As long as is already waited for, or else [`SETTLE`].
    Unchanged,
}

pub struct Files {
    runtime: Runtime<Shared>,
    paths: Vec<PathBuf>,
    /// Directories whose every entry matters.
    whole: Vec<PathBuf>,
    /// What is watched, for the message when it cannot be.
    what: &'static str,
    /// `None` once watching has failed.
    watches: Option<Watches>,
    settling: Option<Pin<Box<dyn Future<Output = ()>>>>,
    /// A directory that cannot be watched has been reported.
    said: bool,
}

impl Files {
    /// Watches `paths`; relative ones are taken from the current directory.
    ///
    /// Must be polled inside `zruntime::block_on`.
    pub fn new(runtime: &Runtime<Shared>, paths: Vec<PathBuf>) -> Self {
        Self::named(runtime, paths, "the configuration")
    }

    /// The same, for files that are `what` in the message when they cannot be watched.
    pub fn named(runtime: &Runtime<Shared>, paths: Vec<PathBuf>, what: &'static str) -> Self {
        let mut files = Self {
            runtime: runtime.clone(),
            paths: absolute(paths),
            whole: Vec::new(),
            what,
            watches: None,
            settling: None,
            said: false,
        };
        files.watch();
        files
    }

    /// Watches every entry of each of `dirs`, which need not exist yet.
    ///
    /// Must be polled inside `zruntime::block_on`.
    pub fn directories(runtime: &Runtime<Shared>, dirs: Vec<PathBuf>, what: &'static str) -> Self {
        let mut files = Self {
            runtime: runtime.clone(),
            paths: Vec::new(),
            whole: absolute(dirs),
            what,
            watches: None,
            settling: None,
            said: false,
        };
        files.watch();
        files
    }

    /// As [`Self::set`], for the directories.
    pub fn set_directories(&mut self, dirs: Vec<PathBuf>) {
        let dirs = absolute(dirs);
        if dirs != self.whole {
            self.whole = dirs;
            self.watch();
        }
    }

    /// Watches `paths` instead, if they are others.
    pub fn set(&mut self, paths: Vec<PathBuf>) {
        let paths = absolute(paths);
        if paths != self.paths {
            self.paths = paths;
            self.watch();
        }
    }

    /// The set of watches as the paths are now.
    fn watch(&mut self) {
        self.watches = Watches::new(&self.runtime, &self.paths, &self.whole, &mut self.said)
            .map_err(|e| failed(self.what, e))
            .ok();
    }

    /// Ready when something has changed and has been left alone for a moment.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        while let Some(watches) = &self.watches {
            match watches.poll(cx) {
                Poll::Ready(Ok(None)) => {}
                Poll::Ready(Ok(Some(wait))) => {
                    let wait = match wait {
                        Wait::For(wait) => Some(wait),
                        Wait::Unchanged => self.settling.is_none().then_some(SETTLE),
                    };
                    if let Some(wait) = wait {
                        self.settling = Some(Box::pin(self.runtime.sleep(wait)));
                    }
                    // What the paths lead to may be elsewhere now.
                    self.watch();
                }
                Poll::Ready(Err(e)) => {
                    failed(self.what, e);
                    self.watches = None;
                }
                Poll::Pending => break,
            }
        }
        let Some(settling) = &mut self.settling else {
            return Poll::Pending;
        };
        std::task::ready!(settling.as_mut().poll(cx));
        self.settling = None;
        Poll::Ready(())
    }
}

fn absolute(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths
        .into_iter()
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .collect()
}

fn failed(what: &str, e: io::Error) {
    eprintln!("specbar: cannot watch {what}: {e}; changes need a restart");
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::future::poll_fn;
    use std::os::unix::fs::symlink;

    use zruntime::SharedRuntime;

    use super::*;

    /// Whether a change is reported within `millis`.
    async fn reports(files: &mut Files, millis: u64) -> bool {
        let runtime = SharedRuntime::current().unwrap();
        let mut sleep = std::pin::pin!(runtime.sleep(Duration::from_millis(millis)));
        poll_fn(|cx| {
            if files.poll(cx).is_ready() {
                return Poll::Ready(true);
            }
            sleep.as_mut().poll(cx).map(|()| false)
        })
        .await
    }

    /// Runs `test` with a directory of its own and a watch on `path` in it.
    fn with(name: &str, path: &str, test: impl AsyncFnOnce(&Path, &mut Files)) {
        let dir = std::env::temp_dir().join(format!("specbar-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        zruntime::block_on(async {
            let runtime = SharedRuntime::current().unwrap();
            let mut files = Files::new(&runtime, vec![dir.join(path)]);
            test(&dir, &mut files).await;
        });
        fs::remove_dir_all(&dir).unwrap();
    }

    const SOON: u64 = 4000;
    const QUIET: u64 = 400;

    #[test]
    fn writes_renames_and_removals_are_told_and_nothing_else() {
        with("files", "sub/conf/config.toml", async |dir, files| {
            // Neither directory is there yet.
            fs::write(dir.join("other"), "x").unwrap();
            assert!(!reports(files, QUIET).await);
            fs::create_dir_all(dir.join("sub/conf")).unwrap();
            assert!(reports(files, SOON).await);
            let config = dir.join("sub/conf/config.toml");
            fs::write(&config, "a").unwrap();
            assert!(reports(files, SOON).await);
            // Other files of the directory, and above it, say nothing.
            fs::write(dir.join("sub/conf/other"), "x").unwrap();
            fs::write(dir.join("sub/other"), "x").unwrap();
            assert!(!reports(files, QUIET).await);
            // In place.
            fs::write(&config, "b").unwrap();
            assert!(reports(files, SOON).await);
            assert!(!reports(files, QUIET).await);
            // By rename.
            fs::write(dir.join("sub/conf/new"), "c").unwrap();
            fs::rename(dir.join("sub/conf/new"), &config).unwrap();
            assert!(reports(files, SOON).await);
            // Removed and made again, which is told once.
            fs::remove_file(&config).unwrap();
            fs::write(&config, "d").unwrap();
            assert!(reports(files, SOON).await);
            assert!(!reports(files, 1500).await);
            // The whole directory goes and comes back.
            fs::remove_dir_all(dir.join("sub")).unwrap();
            assert!(reports(files, SOON).await);
            fs::create_dir_all(dir.join("sub/conf")).unwrap();
            fs::write(&config, "e").unwrap();
            assert!(reports(files, SOON).await);
            fs::write(&config, "f").unwrap();
            assert!(reports(files, SOON).await);
        });
    }

    #[test]
    fn a_whole_directory_tells_of_every_entry_and_of_appearing() {
        let dir = std::env::temp_dir().join(format!("specbar-watch-dirs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("here")).unwrap();
        zruntime::block_on(async {
            let runtime = SharedRuntime::current().unwrap();
            let whole = vec![dir.join("here"), dir.join("later/apps")];
            let mut files = Files::directories(&runtime, whole, "test");
            std::fs::write(dir.join("here/a.desktop"), "x").unwrap();
            assert!(reports(&mut files, 2000).await, "written");
            std::fs::remove_file(dir.join("here/a.desktop")).unwrap();
            assert!(reports(&mut files, 3000).await, "removed");
            std::fs::write(dir.join("other"), "x").unwrap();
            assert!(!reports(&mut files, 300).await, "beside it");
            std::fs::create_dir(dir.join("later")).unwrap();
            assert!(reports(&mut files, 2000).await, "a parent appears");
            std::fs::create_dir(dir.join("later/apps")).unwrap();
            assert!(reports(&mut files, 2000).await, "it appears");
            std::fs::write(dir.join("later/apps/b.desktop"), "x").unwrap();
            assert!(reports(&mut files, 2000).await, "written into it");
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn swapped_links_are_followed() {
        with("links", "home/conf/config.toml", async |dir, files| {
            // As managers of dotfiles do it: the file is a link into a store, through another link.
            for generation in ["one", "two"] {
                let store = dir.join("store").join(generation);
                fs::create_dir_all(&store).unwrap();
                fs::write(store.join("real"), generation).unwrap();
                symlink(store.join("real"), store.join("config.toml")).unwrap();
            }
            fs::create_dir_all(dir.join("home/conf")).unwrap();
            let config = dir.join("home/conf/config.toml");
            symlink(dir.join("store/one/config.toml"), &config).unwrap();
            assert!(reports(files, SOON).await);
            let swap = |link: &Path, target: &str| {
                symlink(dir.join(target), dir.join("swap")).unwrap();
                fs::rename(dir.join("swap"), link).unwrap();
            };
            swap(&config, "store/two/config.toml");
            assert!(reports(files, SOON).await);
            // The target is watched now, the old one no more.
            fs::write(dir.join("store/two/real"), "new").unwrap();
            assert!(reports(files, SOON).await);
            fs::write(dir.join("store/one/real"), "old").unwrap();
            assert!(!reports(files, QUIET).await);
            // The directory becomes a relative link, as in a dotfiles repository.
            fs::remove_dir_all(dir.join("home/conf")).unwrap();
            fs::create_dir(dir.join("dotfiles")).unwrap();
            fs::write(dir.join("dotfiles/config.toml"), "x").unwrap();
            symlink("../dotfiles", dir.join("home/conf")).unwrap();
            assert!(reports(files, SOON).await);
            fs::write(dir.join("dotfiles/config.toml"), "y").unwrap();
            assert!(reports(files, SOON).await);
            // And the link to the directory is swapped.
            swap(&dir.join("home/conf"), "store/one");
            assert!(reports(files, SOON).await);
            fs::write(dir.join("store/one/real"), "z").unwrap();
            assert!(reports(files, SOON).await);
        });
    }

    #[test]
    fn a_loop_of_links_ends() {
        with("loop", "a", async |dir, files| {
            symlink("b", dir.join("a")).unwrap();
            symlink("a", dir.join("b")).unwrap();
            assert!(reports(files, SOON).await);
            fs::remove_file(dir.join("a")).unwrap();
            fs::write(dir.join("a"), "x").unwrap();
            assert!(reports(files, SOON).await);
        });
    }
}
