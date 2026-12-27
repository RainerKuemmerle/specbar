//! Fonts: lookup by family, line metrics and glyph images.

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Family, FontSystem, Hinting, Metrics, Shaping, SwashCache,
    SwashContent, Wrap, fontdb,
};

use crate::config::Font;

/// Points to logical pixels at 96 dpi, as Pango does.
pub fn pixels(points: f32) -> f32 {
    points * 96.0 / 72.0
}

/// Fonts are read when first used.
#[derive(Default)]
pub struct Text {
    fonts: Option<Fonts>,
    /// By family and the bits of the size.
    metrics: HashMap<(String, u32), LineMetrics>,
    /// Families already reported as missing.
    missing: Vec<String>,
    covered: HashMap<(String, String), bool>,
    /// Which icon font has a string of private use characters.
    icon_families: HashMap<String, Option<String>>,
    /// Short lines already shaped, by text, family and the bits of the size. A calendar of a
    /// year draws some hundred of them, mostly the same few, again at every move of the pointer.
    shaped: HashMap<(String, String, u32), Rc<Shaped>>,
}

/// A line as shaped: where each of its glyphs goes, and how wide it is.
struct Shaped {
    glyphs: Vec<(CacheKey, i32, i32)>,
    advance: i32,
}

/// A glyph of a line: what and where to draw, and which bytes of the text it is of.
struct Placed {
    key: CacheKey,
    x: i32,
    y: i32,
    start: usize,
    end: usize,
    pen: i32,
    width: i32,
}

struct Fonts {
    system: FontSystem,
    cache: SwashCache,
}

/// One line of wrapped text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    /// Its paragraph reads from right to left.
    pub rtl: bool,
}

/// The height of a line of one font, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineMetrics {
    /// From the top of the line to the baseline.
    pub ascent: i32,
    pub height: i32,
}

/// A glyph image, placed relative to the start of the baseline.
pub struct Glyph<'a> {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub image: GlyphImage<'a>,
}

pub enum GlyphImage<'a> {
    /// Coverage, one byte per pixel, to be filled with the text's colour.
    Mask(&'a [u8]),
    /// Of a colour font, such as emoji: RGBA with straight alpha.
    Color(&'a [u8]),
}

/// Glyph images kept for reuse. Window titles can name any number of them.
const MAX_CACHED_GLYPHS: usize = 1024;
/// Shaped lines kept, and the longest text in bytes that is kept: titles can be anything.
const MAX_SHAPED: usize = 1024;
const MAX_SHAPED_LENGTH: usize = 64;

/// Whether `line` consists of characters whose meaning each font chooses.
fn is_private(line: &str) -> bool {
    !line.is_empty()
        && line
            .chars()
            .all(|c| matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10fffd}'))
}

/// Fonts looked for, in this order, behind the generic families.
const MONOSPACE: [&str; 4] = [
    "DejaVu Sans Mono",
    "Noto Sans Mono",
    "Liberation Mono",
    "Ubuntu Mono",
];
const SANS: [&str; 4] = ["DejaVu Sans", "Noto Sans", "Liberation Sans", "Ubuntu"];
const SERIF: [&str; 3] = ["DejaVu Serif", "Noto Serif", "Liberation Serif"];

/// `fontdb` names fonts for the generic families that need not be installed. Each gets the first
/// installed of a short list, else any face of its kind, else any face.
fn bind_generic(db: &mut fontdb::Database) {
    let pick = |db: &fontdb::Database, names: &[&str], monospaced: bool| {
        let has = |name: &str| {
            db.faces()
                .any(|face| face.families.iter().any(|(family, _)| family == name))
        };
        names
            .iter()
            .find(|name| has(name))
            .map(|name| (*name).to_owned())
            .or_else(|| {
                // The first by name, so that the choice does not change with the order of files.
                db.faces()
                    .filter(|face| face.monospaced == monospaced)
                    .filter_map(|face| face.families.first())
                    .map(|(family, _)| family.clone())
                    .min()
            })
            .or_else(|| {
                db.faces()
                    .filter_map(|face| face.families.first())
                    .map(|(family, _)| family.clone())
                    .min()
            })
    };
    if let Some(family) = pick(db, &MONOSPACE, true) {
        db.set_monospace_family(family);
    }
    if let Some(family) = pick(db, &SANS, false) {
        db.set_sans_serif_family(family);
    }
    if let Some(family) = pick(db, &SERIF, false) {
        db.set_serif_family(family);
    }
}

/// The fonts of the system and the user.
fn database() -> fontdb::Database {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    // Not every fontconfig setup lists these.
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        for dir in [".local/share/fonts", ".nix-profile/share/fonts"] {
            db.load_fonts_dir(home.join(dir));
        }
    }
    db
}

/// The names of the installed families, for a check of the configuration.
pub(crate) fn families() -> std::collections::HashSet<String> {
    let db = database();
    let faces = db.faces();
    faces
        .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
        .collect()
}

fn load() -> Fonts {
    let mut db = database();
    if db.is_empty() {
        eprintln!(
            "specbar: no font is installed, so nothing written is shown: install one, such as \
             DejaVu, and start specbar again"
        );
    }
    bind_generic(&mut db);
    let locale = std::env::var("LANG").unwrap_or_default();
    let locale = locale
        .split('.')
        .next()
        .unwrap_or_default()
        .replace('_', "-");
    Fonts {
        system: FontSystem::new_with_locale_and_db(locale, db),
        cache: SwashCache::new(),
    }
}

impl Text {
    fn fonts(&mut self) -> &mut Fonts {
        self.fonts.get_or_insert_with(load)
    }

    /// Whether there is no font at all, with which cosmic-text would panic.
    fn fontless(&mut self) -> bool {
        self.fonts().system.db().is_empty()
    }

    /// Drops the glyph images once there are many, after text of arbitrary content.
    pub fn trim(&mut self) {
        if let Some(fonts) = &mut self.fonts
            && fonts.cache.image_cache.len() > MAX_CACHED_GLYPHS
        {
            fonts.cache.image_cache = Default::default();
        }
    }

    /// The family to ask for: `font`'s, or monospace if there is none of that name.
    fn family<'f>(&mut self, font: &'f Font) -> Family<'f> {
        match font.family.as_str() {
            "monospace" => return Family::Monospace,
            "sans-serif" => return Family::SansSerif,
            "serif" => return Family::Serif,
            _ => {}
        }
        // That has been said.
        if self.fontless() {
            return Family::Monospace;
        }
        let known = self
            .fonts()
            .system
            .db()
            .faces()
            .any(|face| face.families.iter().any(|(name, _)| *name == font.family));
        if known {
            return Family::Name(&font.family);
        }
        if !self.missing.contains(&font.family) {
            eprintln!(
                "specbar: no font of family {:?}, using a monospace font",
                font.family
            );
            self.missing.push(font.family.clone());
        }
        Family::Monospace
    }

    /// Whether there is a font to draw `line` with, asked for in `font`: fonts are searched for
    /// each character. A character of the private use areas means what its font says, so for
    /// those only the font asked for and icon fonts count.
    pub fn covers(&mut self, line: &str, font: &Font) -> bool {
        if self.fontless() {
            return false;
        }
        if is_private(line) {
            let family = self.family(font);
            return self.has(family, line) || self.icon_family(line).is_some();
        }
        let key = (font.family.clone(), line.to_owned());
        if let Some(&known) = self.covered.get(&key) {
            return known;
        }
        let family = self.family(font);
        let system = &mut self.fonts().system;
        let mut buffer = Buffer::new(system, Metrics::new(16.0, 32.0));
        buffer.set_size(None, None);
        let attrs = Attrs::new().family(family);
        buffer.set_text(line, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(system, false);
        let covered = buffer
            .layout_runs()
            .all(|run| run.glyphs.iter().all(|glyph| glyph.glyph_id != 0));
        // Asked only of the configured glyphs.
        self.covered.insert(key, covered);
        covered
    }

    /// Whether the face of `family` itself has every character of `line`.
    fn has(&mut self, family: Family<'_>, line: &str) -> bool {
        let system = &mut self.fonts().system;
        let query = fontdb::Query {
            families: &[family],
            ..Default::default()
        };
        let Some(id) = system.db().query(&query) else {
            return false;
        };
        system
            .get_font(id, fontdb::Weight::NORMAL)
            .is_some_and(|font| {
                let map = font.as_swash().charmap();
                line.chars().all(|c| map.map(c) != 0)
            })
    }

    /// The installed icon font that has `line`, of private use characters.
    fn icon_family(&mut self, line: &str) -> Option<String> {
        if let Some(known) = self.icon_families.get(line) {
            return known.clone();
        }
        let mut names: Vec<String> = self
            .fonts()
            .system
            .db()
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
            .filter(|name| name.contains("Nerd Font") || name.contains("Awesome"))
            .collect();
        // Symbols alone first, then the single-width ones, then by name.
        names.sort_by_key(|name| {
            (
                !name.starts_with("Symbols"),
                !name.ends_with("Mono"),
                name.clone(),
            )
        });
        names.dedup();
        let found = names
            .into_iter()
            .find(|name| self.has(Family::Name(name), line));
        // A title could be of such characters, too.
        if self.icon_families.len() >= MAX_CACHED_GLYPHS {
            self.icon_families.clear();
        }
        self.icon_families.insert(line.to_owned(), found.clone());
        found
    }

    /// Breaks `text` into lines of at most `width` physical pixels, at words where possible and
    /// at its newlines.
    pub fn wrap(&mut self, text: &str, font: &Font, size: f32, width: f32) -> Vec<Line> {
        if self.fontless() {
            return Vec::new();
        }
        let family = self.family(font);
        let system = &mut self.fonts().system;
        let mut buffer = Buffer::new(system, Metrics::new(size, size * 2.0));
        // Whole-pixel advances, as they are drawn.
        buffer.set_hinting(Hinting::Enabled);
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(Some(width), None);
        let attrs = Attrs::new().family(family);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(system, false);
        buffer
            .layout_runs()
            .map(|run| {
                let start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
                let end = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
                Line {
                    text: run
                        .text
                        .get(start..end)
                        .unwrap_or_default()
                        .trim_end()
                        .to_owned(),
                    rtl: run.rtl,
                }
            })
            .collect()
    }

    /// Ascent and descent are rounded up separately, as Pango does.
    pub fn line_metrics(&mut self, font: &Font) -> LineMetrics {
        let key = (font.family.clone(), font.size.to_bits());
        if let Some(&known) = self.metrics.get(&key) {
            return known;
        }
        let metrics = self.measure(font);
        self.metrics.insert(key, metrics);
        metrics
    }

    fn measure(&mut self, font: &Font) -> LineMetrics {
        let size = pixels(font.size);
        let family = self.family(font);
        let system = &mut self.fonts().system;
        let query = fontdb::Query {
            families: &[family],
            ..Default::default()
        };
        let face = system
            .db()
            .query(&query)
            .or_else(|| system.db().faces().next().map(|face| face.id));
        let metrics = face
            .and_then(|id| system.get_font(id, fontdb::Weight::NORMAL))
            .map(|font| font.as_swash().metrics(&[]));
        let (ascent, descent) = match metrics {
            Some(m) if m.units_per_em > 0 => {
                let unit = size / f32::from(m.units_per_em);
                (m.ascent.abs() * unit, m.descent.abs() * unit)
            }
            _ => (size * 0.8, size * 0.2),
        };
        // Allow for float error in sizes that are whole numbers.
        let up = |v: f32| (v - 0.001).ceil() as i32;
        LineMetrics {
            ascent: up(ascent),
            height: up(ascent) + up(descent),
        }
    }

    /// The width of `text` at `scale`, in 120ths, in logical pixels and rounded up.
    pub fn advance(&mut self, text: &str, font: &Font, scale: u32) -> i32 {
        let size = pixels(font.size) * scale as f32 / crate::paint::UNSCALED as f32;
        let physical = self.glyphs(text, font, size, |_| {});
        let (physical, scale) = (i64::from(physical.max(0)), i64::from(scale.max(1)));
        let logical = (physical * i64::from(crate::paint::UNSCALED) + scale - 1) / scale;
        i32::try_from(logical).unwrap_or(i32::MAX)
    }

    /// From where to where the characters in the bytes `range` of `text` are drawn, in physical
    /// pixels from its start, as [`Self::glyphs`] draws them: also where another font stands in
    /// for a character, or the line reads from right to left. An empty range, or one of which
    /// nothing is drawn, is at the line's end.
    pub fn span(
        &mut self,
        text: &str,
        font: &Font,
        size: f32,
        range: std::ops::Range<usize>,
    ) -> (i32, i32) {
        if self.fontless() {
            return (0, 0);
        }
        let (placed, advance) = self.place(text, font, size);
        placed
            .iter()
            .filter(|p| p.start < range.end && p.end > range.start)
            .fold(None, |found: Option<(i32, i32)>, p| {
                let (from, to) = found.unwrap_or((p.pen, p.pen + p.width));
                Some((from.min(p.pen), to.max(p.pen + p.width)))
            })
            .unwrap_or((advance, advance))
    }

    /// Shapes and rasterizes `text` at `size` physical pixels. Returns the advance width and
    /// calls `draw` for every glyph.
    pub fn glyphs(
        &mut self,
        text: &str,
        font: &Font,
        size: f32,
        mut draw: impl FnMut(Glyph<'_>),
    ) -> i32 {
        if self.fontless() {
            return 0;
        }
        let shaped = self.shaped(text, font, size);
        let Fonts { system, cache } = self.fonts();
        for &(key, x, y) in &shaped.glyphs {
            let Some(image) = cache.get_image(system, key) else {
                continue;
            };
            let pixels = match image.content {
                SwashContent::Mask => GlyphImage::Mask(&image.data),
                SwashContent::Color => GlyphImage::Color(&image.data),
                SwashContent::SubpixelMask => continue,
            };
            draw(Glyph {
                x: x + image.placement.left,
                y: y - image.placement.top,
                width: image.placement.width as usize,
                height: image.placement.height as usize,
                image: pixels,
            });
        }
        shaped.advance
    }

    fn shaped(&mut self, text: &str, font: &Font, size: f32) -> Rc<Shaped> {
        let key = (text.len() <= MAX_SHAPED_LENGTH)
            .then(|| (text.to_owned(), font.family.clone(), size.to_bits()));
        if let Some(known) = key.as_ref().and_then(|key| self.shaped.get(key)) {
            return known.clone();
        }
        let shaped = Rc::new(self.shape(text, font, size));
        if let Some(key) = key {
            if self.shaped.len() >= MAX_SHAPED {
                self.shaped.clear();
            }
            self.shaped.insert(key, shaped.clone());
        }
        shaped
    }

    fn shape(&mut self, text: &str, font: &Font, size: f32) -> Shaped {
        let (placed, advance) = self.place(text, font, size);
        let glyphs = placed.into_iter().map(|p| (p.key, p.x, p.y)).collect();
        Shaped { glyphs, advance }
    }

    /// Where each glyph of `text` goes, from left to right, and how wide the line is.
    fn place(&mut self, text: &str, font: &Font, size: f32) -> (Vec<Placed>, i32) {
        let mut family = self.family(font);
        // A glyph that the font asked for lacks comes from an icon font, not from any that
        // happens to use the same private code.
        let substitute = if is_private(text) && !self.has(family, text) {
            self.icon_family(text)
        } else {
            None
        };
        if let Some(name) = &substitute {
            family = Family::Name(name);
        }
        let system = &mut self.fonts().system;
        let mut buffer = Buffer::new(system, Metrics::new(size, size * 2.0));
        buffer.set_size(None, None);
        let attrs = Attrs::new().family(family);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(system, false);

        let Some(run) = buffer.layout_runs().next() else {
            return (Vec::new(), 0);
        };
        // Advances are whole pixels, as with Pango's metrics hinting, so that every glyph sits
        // on the pixel grid and nothing is blurred.
        let mut pen = 0;
        // Right-to-left runs come in reading order; the pen goes from left to right.
        let mut glyphs: Vec<_> = run.glyphs.iter().collect();
        glyphs.sort_by(|a, b| a.x.total_cmp(&b.x));
        let placed = glyphs
            .into_iter()
            .map(|glyph| {
                let physical = glyph.physical((0.0, 0.0), 1.0);
                let mut key = physical.cache_key;
                key.x_bin = cosmic_text::SubpixelBin::Zero;
                let x = pen + (glyph.x_offset * glyph.font_size).round() as i32;
                let width = glyph.w.round() as i32;
                let from = pen;
                pen += width;
                Placed {
                    key,
                    x,
                    y: physical.y,
                    start: glyph.start,
                    end: glyph.end,
                    pen: from,
                    width,
                }
            })
            .collect();
        (placed, pen)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_span_is_where_its_characters_are_drawn() {
        let mut text = super::Text::default();
        let font = super::Font {
            family: "monospace".to_owned(),
            size: 10.0,
        };
        let line = "ab 日本 cd";
        let advance = |text: &mut super::Text, line: &str| text.glyphs(line, &font, 20.0, |_| {});
        let at = line.find('c').unwrap();
        let (from, to) = text.span(line, &font, 20.0, at..at + 2);
        assert_eq!(from, advance(&mut text, &line[..at]));
        assert_eq!(to, advance(&mut text, line));
        // Nothing, or nothing that is drawn, is at the end.
        let end = advance(&mut text, line);
        assert_eq!(text.span(line, &font, 20.0, 0..0), (end, end));
    }

    use super::*;

    #[test]
    fn short_lines_are_shaped_once_and_only_so_many_are_kept() {
        let font = Font {
            family: "monospace".to_owned(),
            size: 10.0,
        };
        let mut text = Text::default();
        let drawn = |text: &mut Text, line: &str| {
            let mut at = Vec::new();
            let advance = text.glyphs(line, &font, 13.0, |g| at.push((g.x, g.y, g.width)));
            (advance, at)
        };
        let first = drawn(&mut text, "28");
        assert_eq!(drawn(&mut text, "28"), first);
        assert_eq!(text.shaped.len(), usize::from(!text.fontless()));
        // A title as long as it pleases is not kept, and there is an end to the short ones.
        drawn(&mut text, &"x".repeat(MAX_SHAPED_LENGTH + 1));
        for n in 0..MAX_SHAPED + 10 {
            drawn(&mut text, &n.to_string());
            assert!(text.shaped.len() <= MAX_SHAPED);
        }
        assert_eq!(drawn(&mut text, "28"), first);
    }

    #[test]
    fn without_any_font_nothing_is_drawn_and_nothing_fails() {
        let db = fontdb::Database::new();
        let mut text = Text {
            fonts: Some(Fonts {
                system: FontSystem::new_with_locale_and_db("en".to_owned(), db),
                cache: SwashCache::new(),
            }),
            ..Text::default()
        };
        for family in ["monospace", "sans-serif", "Not installed"] {
            let font = Font {
                family: family.to_owned(),
                size: 10.0,
            };
            assert_eq!(text.glyphs("12:30 \u{f240}", &font, 13.0, |_| panic!()), 0);
            assert_eq!(text.advance("12:30", &font, 120), 0);
            assert!(
                text.wrap("a tooltip\nof two lines", &font, 13.0, 50.0)
                    .is_empty()
            );
            assert!(!text.covers("a", &font) && !text.covers("\u{f240}", &font));
            assert!(text.line_metrics(&font).height > 0);
        }
    }

    #[test]
    fn generic_families_get_installed_fonts_without_a_complaint() {
        let mut text = Text::default();
        for family in ["monospace", "sans-serif", "serif"] {
            let font = Font {
                family: family.to_owned(),
                size: 10.0,
            };
            assert!(text.line_metrics(&font).height > 0);
        }
        assert!(text.missing.is_empty(), "{:?}", text.missing);
    }

    #[test]
    fn the_generic_family_is_the_first_installed_of_the_list_or_any() {
        let mut db = fontdb::Database::new();
        bind_generic(&mut db);
        // Nothing installed: nothing to name, and no panic.
        db.load_system_fonts();
        if db.faces().next().is_none() {
            return;
        }
        bind_generic(&mut db);
        for family in [
            fontdb::Family::Monospace,
            fontdb::Family::SansSerif,
            fontdb::Family::Serif,
        ] {
            let name = db.family_name(&family).to_owned();
            let installed = db
                .faces()
                .any(|face| face.families.iter().any(|(f, _)| *f == name));
            assert!(installed, "{name}");
        }
    }

    #[test]
    fn a_character_that_no_font_has_is_not_covered() {
        let mut text = Text::default();
        let font = Font {
            family: "monospace".to_owned(),
            size: 10.0,
        };
        if text.fonts().system.db().faces().next().is_none() {
            return;
        }
        assert!(text.covers("A1", &font));
        assert!(text.covers("", &font));
        // The last character of the supplementary private use area B.
        assert!(!text.covers("\u{10fffd}", &font));
    }

    #[test]
    fn private_use_characters_are_told_from_text() {
        assert!(is_private("\u{f008e}"));
        assert!(is_private("\u{e000}\u{f1e6}"));
        for text in ["", "A", "\u{f008e} 1"] {
            assert!(!is_private(text), "{text:?}");
        }
    }

    #[test]
    fn points_are_converted_at_96_dpi() {
        assert_eq!(pixels(9.0), 12.0);
        assert!((pixels(8.0) - 10.667).abs() < 0.001);
    }
}
