//! Fonts: lookup by family, line metrics and glyph images.

use std::path::PathBuf;

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Hinting, Metrics, Shaping, SwashCache, SwashContent, Wrap,
    fontdb,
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
    /// Families already reported as missing.
    missing: Vec<String>,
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

fn load() -> Fonts {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    // Not every fontconfig setup lists these.
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        for dir in [".local/share/fonts", ".nix-profile/share/fonts"] {
            db.load_fonts_dir(home.join(dir));
        }
    }
    db.set_monospace_family("DejaVu Sans Mono");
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

    /// Breaks `text` into lines of at most `width` physical pixels, at words where possible and
    /// at its newlines.
    pub fn wrap(&mut self, text: &str, font: &Font, size: f32, width: f32) -> Vec<Line> {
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

    /// Shapes and rasterizes `text` at `size` physical pixels. Returns the advance width and
    /// calls `draw` for every glyph.
    pub fn glyphs(
        &mut self,
        text: &str,
        font: &Font,
        size: f32,
        mut draw: impl FnMut(Glyph<'_>),
    ) -> i32 {
        let family = self.family(font);
        let Fonts { system, cache } = self.fonts();
        let mut buffer = Buffer::new(system, Metrics::new(size, size * 2.0));
        buffer.set_size(None, None);
        let attrs = Attrs::new().family(family);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(system, false);

        let Some(run) = buffer.layout_runs().next() else {
            return 0;
        };
        // Advances are whole pixels, as with Pango's metrics hinting, so that every glyph sits
        // on the pixel grid and nothing is blurred.
        let mut pen = 0;
        // Right-to-left runs come in reading order; the pen goes from left to right.
        let mut glyphs: Vec<_> = run.glyphs.iter().collect();
        glyphs.sort_by(|a, b| a.x.total_cmp(&b.x));
        for glyph in glyphs {
            let physical = glyph.physical((0.0, 0.0), 1.0);
            let mut key = physical.cache_key;
            key.x_bin = cosmic_text::SubpixelBin::Zero;
            let x = pen + (glyph.x_offset * glyph.font_size).round() as i32;
            pen += glyph.w.round() as i32;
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
                y: physical.y - image.placement.top,
                width: image.placement.width as usize,
                height: image.placement.height as usize,
                image: pixels,
            });
        }
        pen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_are_converted_at_96_dpi() {
        assert_eq!(pixels(9.0), 12.0);
        assert!((pixels(8.0) - 10.667).abs() < 0.001);
    }
}
