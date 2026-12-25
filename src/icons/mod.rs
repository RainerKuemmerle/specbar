//! Icons by theme name or path, rendered at exact pixel sizes and cached. The launcher uses it;
//! tasks, the tray and the battery will.

mod decode;
pub mod helper;
pub mod theme;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;

use crate::asb::Asb;
use crate::style::Color;
use crate::tray::Image;
use helper::Helper;
use theme::{Dirs, Themes};

/// The largest size rendered, in device pixels.
const MAX_PIXELS: u32 = 512;
/// How many images are kept; the least recently used goes first.
const MAX_CACHED: usize = 256;
const KNOWN: Duration = Duration::from_secs(60);
/// The theme icon shown for what has none.
const FALLBACK: &str = "application-x-executable";

#[derive(Clone, PartialEq, Eq)]
struct Key {
    name: String,
    px: u32,
    adjust: [Asb; 2],
    /// Only a symbolic icon is drawn in it, but which names those are is known after the lookup.
    color: Color,
    revision: u64,
}

pub struct Icons {
    theme: String,
    /// Read when first needed.
    themes: Option<Themes>,
    dirs: Option<Dirs>,
    /// The most recently used last.
    cache: Vec<(Key, Rc<Pixmap>)>,
    /// Names already reported.
    missing: HashSet<String>,
    /// Draws the SVG files that a program named by their path: they may come from anyone, while
    /// those of the theme directories were installed. `None` in tests, whose program is no helper.
    helper: Option<Helper>,
    /// What [`Self::has`] found, and when.
    known: HashMap<String, (bool, Instant)>,
}

impl Icons {
    pub fn new(theme: &str) -> Self {
        Self {
            theme: theme.to_owned(),
            themes: None,
            dirs: None,
            cache: Vec::new(),
            missing: HashSet::new(),
            helper: Some(Helper::default()),
            known: HashMap::new(),
        }
    }

    /// Looks in `dirs` instead of the directories of the environment, and draws everything itself.
    pub fn with_dirs(theme: &str, dirs: Dirs) -> Self {
        Self {
            dirs: Some(dirs),
            helper: None,
            ..Self::new(theme)
        }
    }

    /// The icon `name`, a theme name or an absolute path, as a square of `px` device pixels,
    /// adjusted by one adjustment after the other. A symbolic icon is drawn in `color`. A missing
    /// or broken one gives the fallback image. `None` only for a size of zero or an absurd one.
    pub fn get(
        &mut self,
        name: &str,
        px: u32,
        adjust: [Asb; 2],
        color: Color,
    ) -> Option<Rc<Pixmap>> {
        self.get_revision(name, 0, px, adjust, color)
    }

    /// As [`Self::get`], for a file that may be written again: another `revision` reads it anew.
    pub fn get_revision(
        &mut self,
        name: &str,
        revision: u64,
        px: u32,
        adjust: [Asb; 2],
        color: Color,
    ) -> Option<Rc<Pixmap>> {
        if px == 0 || px > MAX_PIXELS {
            return None;
        }
        let key = Key {
            name: name.to_owned(),
            px,
            adjust,
            color,
            revision,
        };
        if let Some(found) = self.cache.iter().position(|(k, _)| *k == key) {
            let used = self.cache.remove(found);
            self.cache.push(used);
            return self.cache.last().map(|(_, image)| Rc::clone(image));
        }
        let mut rgba = self.load(name, px, color);
        for asb in adjust {
            asb.apply(&mut rgba);
        }
        let image = Rc::new(premultiplied(rgba, px)?);
        if self.cache.len() >= MAX_CACHED {
            self.cache.remove(0);
        }
        self.cache.push((key, Rc::clone(&image)));
        Some(image)
    }

    /// Whether [`Self::get`] of these would be answered from the cache.
    pub fn cached(&self, name: &str, px: u32, adjust: [Asb; 2], color: Color) -> bool {
        self.cache.iter().any(|(k, _)| {
            k.name == name
                && k.px == px
                && k.adjust == adjust
                && k.color == color
                && k.revision == 0
        })
    }

    /// An image that is already pixels, scaled to a square of `px` and adjusted. Not cached: it
    /// is small, and an application may change it often.
    pub fn pixels(&mut self, image: &Image, px: u32, adjust: [Asb; 2]) -> Option<Rc<Pixmap>> {
        if px == 0 || px > MAX_PIXELS {
            return None;
        }
        let size = (image.width, image.height);
        if image.rgba.len() as u64 != u64::from(size.0) * u64::from(size.1) * 4 || size.0 == 0 {
            return None;
        }
        let mut rgba = decode::fit(&image.rgba, size, px);
        for asb in adjust {
            asb.apply(&mut rgba);
        }
        premultiplied(rgba, px).map(Rc::new)
    }

    /// A PNG in memory, as a menu sends its icons. A broken one gives nothing.
    pub fn png(&mut self, data: &[u8], px: u32, adjust: [Asb; 2]) -> Option<Rc<Pixmap>> {
        if px == 0 || px > MAX_PIXELS {
            return None;
        }
        let mut rgba = decode::png(data, px).ok()?;
        for asb in adjust {
            asb.apply(&mut rgba);
        }
        premultiplied(rgba, px).map(Rc::new)
    }

    /// Whether there is a file for the theme icon `name`, or was within the last minute: a tray
    /// item asks at each of its changes, and the application menu for many names as it opens.
    pub fn has(&mut self, name: &str) -> bool {
        if name.contains('/') {
            return false;
        }
        let known = self.known.get(name);
        if let Some((has, _)) = known.filter(|(_, since)| since.elapsed() < KNOWN) {
            return *has;
        }
        let has = self.themes().find(name, 32).is_some();
        if self.known.len() >= MAX_CACHED {
            self.known.clear();
        }
        self.known.insert(name.to_owned(), (has, Instant::now()));
        has
    }

    fn themes(&mut self) -> &Themes {
        self.themes.get_or_insert_with(|| {
            let dirs = self.dirs.take().unwrap_or_else(Dirs::from_env);
            Themes::load(dirs, &self.theme)
        })
    }

    /// Straight RGBA.
    fn load(&mut self, name: &str, px: u32, color: Color) -> Vec<u8> {
        self.themes();
        let Some(themes) = &self.themes else {
            return placeholder(px);
        };
        let helper = &mut self.helper;
        let mut load = |name: &str| {
            let file = themes
                .find(name, px)
                .ok_or_else(|| "no such icon".to_owned())?;
            let tint = theme::is_symbolic(&file).then_some(color);
            let helper = helper.as_mut().filter(|_| name.starts_with('/'));
            decode::load(&file, px, tint, helper).map_err(|e| format!("{}: {e}", file.display()))
        };
        // An empty name asks for the fallback.
        let found = (!name.is_empty()).then(|| load(name));
        match found {
            Some(Ok(rgba)) => return rgba,
            Some(Err(e))
                if self.missing.len() < MAX_CACHED && self.missing.insert(name.to_owned()) =>
            {
                eprintln!("specbar: icon {name:?}: {e}");
            }
            Some(Err(_)) => {}
            None => {}
        }
        load(FALLBACK).unwrap_or_else(|_| placeholder(px))
    }
}

/// A grey square with a lighter frame, for systems without even the fallback icon.
fn placeholder(px: u32) -> Vec<u8> {
    let margin = px / 8;
    let inner = margin..px - margin;
    (0..px)
        .flat_map(|y| (0..px).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            if !inner.contains(&x) || !inner.contains(&y) {
                return [0; 4];
            }
            let edge = x == margin || y == margin || x == px - margin - 1 || y == px - margin - 1;
            if edge {
                [0xe0, 0xe0, 0xe0, 0xff]
            } else {
                [0x80, 0x80, 0x80, 0xff]
            }
        })
        .collect()
}

fn premultiplied(mut rgba: Vec<u8>, px: u32) -> Option<Pixmap> {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let a = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * a + 127) / 255) as u8;
        }
    }
    Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(px, px)?)
}

#[cfg(test)]
mod tests {
    use super::theme::tests::Temp;
    use super::*;

    const NONE: [Asb; 2] = [Asb::IDENTITY; 2];
    const INK: Color = Color::rgb(0xe7e7e7, 100);

    fn first(image: &Pixmap) -> [u8; 4] {
        image.data()[..4].try_into().unwrap()
    }

    fn png(temp: &Temp, file: &str, rgba: [u8; 4]) {
        temp.write(
            file,
            decode::tests::encode(1, 1, ::png::ColorType::Rgba, &rgba),
        );
    }

    #[test]
    fn icons_are_adjusted_premultiplied_and_cached() {
        let temp = Temp::new("icons");
        png(&temp, "pixmaps/a.png", [100, 0, 0, 128]);
        let mut icons = Icons::with_dirs("none", temp.dirs());
        let plain = icons.get("a", 4, NONE, INK).unwrap();
        assert_eq!(first(&plain), [50, 0, 0, 128]);
        assert!(Rc::ptr_eq(&plain, &icons.get("a", 4, NONE, INK).unwrap()));
        let bright = [Asb::new(50, 0, 0), Asb::new(100, 0, 10)];
        let adjusted = icons.get("a", 4, bright, INK).unwrap();
        assert_eq!(first(&adjusted), [31, 6, 6, 64]);
        assert_eq!(icons.get("a", 8, NONE, INK).unwrap().width(), 8);
    }

    #[test]
    fn a_missing_or_broken_icon_gives_the_fallback() {
        let temp = Temp::new("fallback");
        temp.write("pixmaps/broken.png", "\u{89}PNG nonsense");
        let mut icons = Icons::with_dirs("none", temp.dirs());
        for name in ["", "missing", "broken"] {
            let image = icons.get(name, 8, NONE, INK).unwrap();
            assert_eq!(image.pixel(4, 4).unwrap().alpha(), 255, "{name}");
            assert_eq!(first(&image), [0; 4]);
        }
        png(
            &temp,
            "pixmaps/application-x-executable.png",
            [0, 9, 0, 255],
        );
        let mut icons = Icons::with_dirs("none", temp.dirs());
        assert_eq!(
            first(&icons.get("missing", 8, NONE, INK).unwrap()),
            [0, 9, 0, 255]
        );
    }

    #[test]
    fn whether_the_theme_has_an_icon_is_remembered_for_a_while() {
        let temp = Temp::new("known");
        let mut icons = Icons::with_dirs("none", temp.dirs());
        assert!(!icons.has("a"));
        png(&temp, "pixmaps/a.png", [9, 9, 9, 255]);
        assert!(!icons.has("a"));
        // As if the time had passed.
        icons.known.clear();
        assert!(icons.has("a"));
        for n in 0..2 * MAX_CACHED {
            icons.has(&n.to_string());
        }
        assert!(icons.known.len() <= MAX_CACHED);
    }

    #[test]
    fn the_cache_is_bounded() {
        let temp = Temp::new("bounded");
        let mut icons = Icons::with_dirs("none", temp.dirs());
        let first = icons.get("", 1, NONE, INK).unwrap();
        for px in 2..=MAX_CACHED as u32 {
            icons.get("", px, NONE, INK).unwrap();
        }
        // used again, so the second is the oldest
        assert!(Rc::ptr_eq(&first, &icons.get("", 1, NONE, INK).unwrap()));
        // one more size than the cache holds
        icons.get("", MAX_CACHED as u32 + 1, NONE, INK).unwrap();
        assert_eq!(icons.cache.len(), MAX_CACHED);
        assert!(icons.cache.iter().any(|(k, _)| k.px == 1));
        assert!(!icons.cache.iter().any(|(k, _)| k.px == 2));
        assert!(icons.get("", 0, NONE, INK).is_none());
        assert!(icons.get("", MAX_PIXELS + 1, NONE, INK).is_none());
    }

    #[test]
    fn a_symbolic_icon_is_cached_for_each_colour() {
        let temp = Temp::new("colours");
        png(&temp, "pixmaps/a-symbolic.png", [9, 9, 9, 255]);
        png(&temp, "pixmaps/b.png", [9, 9, 9, 255]);
        let mut icons = Icons::with_dirs("none", temp.dirs());
        let red = Color::rgb(0xff0000, 100);
        for (name, ink, other) in [
            ("a", [0xe7, 0xe7, 0xe7, 255], [0xff, 0, 0, 255]),
            ("a-symbolic", [0xe7, 0xe7, 0xe7, 255], [0xff, 0, 0, 255]),
            ("b", [9, 9, 9, 255], [9, 9, 9, 255]),
        ] {
            assert_eq!(first(&icons.get(name, 4, NONE, INK).unwrap()), ink);
            assert_eq!(first(&icons.get(name, 4, NONE, red).unwrap()), other);
            assert_eq!(first(&icons.get(name, 4, NONE, INK).unwrap()), ink);
        }
    }
}
