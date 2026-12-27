//! Rasterizes a scene at an output scale.

use std::rc::Rc;

use tiny_skia::{Pixmap, PixmapPaint, Transform};

use crate::config::Font;
use crate::corners::Corners;
use crate::icons::Icons;
use crate::scene::{Align, Op, Picture, Rect};
use crate::style::Color;
use crate::symbols::{self, Symbol};
use crate::text::{GlyphImage, Text, pixels};

/// Scales are in 120ths, as `wp_fractional_scale_v1` gives them.
pub const UNSCALED: u32 = 120;

/// A logical length in physical pixels, rounded half up.
pub fn physical(logical: i32, scale: u32) -> i32 {
    let scaled = i64::from(logical) * i64::from(scale) * 2 + i64::from(UNSCALED);
    scaled.div_euclid(i64::from(UNSCALED) * 2) as i32
}

/// The edges are rounded, so that neighbours share them without gaps or overlaps.
fn scale_rect(rect: Rect, scale: u32) -> Rect {
    let (x, y) = (physical(rect.x, scale), physical(rect.y, scale));
    Rect {
        x,
        y,
        width: physical(rect.x + rect.width, scale) - x,
        height: physical(rect.y + rect.height, scale) - y,
    }
}

/// Premultiplied ARGB8888 pixels, as `wl_shm` takes them on little-endian machines.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// No bar needs more: a compositor that asks for it is not to exhaust the memory.
const MAX_PIXELS: u64 = 1 << 24;

/// Draws `scene` on a transparent image of the given logical size. Returns `None` for a size
/// without pixels, or with more than `MAX_PIXELS`.
pub fn paint(
    scene: &[Op],
    width: i32,
    height: i32,
    scale: u32,
    text: &mut Text,
    icons: &mut Icons,
) -> Option<Image> {
    let width = u32::try_from(physical(width, scale)).ok()?;
    let height = u32::try_from(physical(height, scale)).ok()?;
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    let mut pixmap = Pixmap::new(width, height)?;
    let mut corners = Corners::default();
    let surface = Rect {
        x: 0,
        y: 0,
        width: width as i32,
        height: height as i32,
    };
    for (n, op) in scene.iter().enumerate() {
        if corners.any_open() {
            match op {
                // The sign for a mistake is over everything, and is put where the bar is.
                Op::Symbol {
                    symbol: Symbol::Alert { .. },
                    ..
                } => corners.close_all(&mut pixmap),
                _ => corners.next(&mut pixmap, scale_rect(op.rect(), scale)),
            }
        }
        match op {
            Op::Box {
                rect,
                paint,
                border_width,
                radius,
            } => {
                let outer = scale_rect(*rect, scale);
                // Whole pixels, and at least one, so that lines stay sharp and visible.
                let border = match *border_width {
                    0 => 0,
                    w => physical(w as i32, scale).max(1),
                };
                let border = border
                    .min((outer.width + 1) / 2)
                    .min((outer.height + 1) / 2);
                // At most half of the shorter side, which makes a round end.
                let radius = match *radius {
                    0 => 0,
                    r => physical(r as i32, scale)
                        .min(outer.width / 2)
                        .min(outer.height / 2),
                };
                let inner = outer.inset(border, border);
                let below = inner.y + inner.height;
                let right = inner.x + inner.width;
                let sides = [
                    Rect {
                        height: inner.y - outer.y,
                        ..outer
                    },
                    Rect {
                        y: below,
                        height: outer.y + outer.height - below,
                        ..outer
                    },
                    Rect {
                        width: inner.x - outer.x,
                        y: inner.y,
                        height: inner.height,
                        x: outer.x,
                    },
                    Rect {
                        x: right,
                        width: outer.x + outer.width - right,
                        y: inner.y,
                        height: inner.height,
                    },
                ];
                if radius <= 0 {
                    fill(&mut pixmap, inner, paint.fill);
                    for side in sides {
                        fill(&mut pixmap, side, paint.border);
                    }
                    continue;
                }
                // With nothing to see there is nothing to stick out of.
                if paint.fill.a == 0 && (paint.border.a == 0 || border == 0) {
                    continue;
                }
                let colors = (premultiplied(paint.fill), premultiplied(paint.border));
                // The straight parts, around the corners.
                for area in without_corners(outer, radius) {
                    fill_with(&mut pixmap, overlap(inner, area), colors.0);
                    for side in sides {
                        fill_with(&mut pixmap, overlap(side, area), colors.1);
                    }
                }
                corners.draw(&mut pixmap, outer, (radius, border), colors);
                let whole = n == 0 && outer == surface;
                corners.keep_in(outer, (radius, border), whole);
            }
            Op::Icon {
                rect,
                name,
                adjust,
                color,
            } => {
                draw_icon(&mut pixmap, scale_rect(*rect, scale), |side| {
                    icons.get(name, side, *adjust, *color)
                });
            }
            Op::Image {
                rect,
                picture,
                adjust,
                color,
            } => {
                draw_icon(
                    &mut pixmap,
                    scale_rect(*rect, scale),
                    |side| match picture {
                        Picture::Named { name, revision } => {
                            icons.get_revision(name, *revision, side, *adjust, *color)
                        }
                        Picture::Pixels(image) => icons.pixels(image, side, *adjust),
                        Picture::Png(data) => icons.png(data, side, *adjust),
                    },
                );
            }
            Op::Symbol {
                rect,
                symbol,
                color,
            } => {
                let r = scale_rect(*rect, scale);
                symbols::draw(&mut pixmap, (r.x, r.y, r.width, r.height), *symbol, *color);
            }
            Op::Carets {
                rect,
                from,
                to,
                font,
                color,
                baseline,
            } => {
                let clip = scale_rect(*rect, scale);
                let size = pixels(font.size) * scale as f32 / UNSCALED as f32;
                let caret = Line::shape(text, "^", font, size);
                let base = physical(rect.y + baseline, scale);
                for x in carets(*from, *to, caret.advance) {
                    caret.blend(&mut pixmap, clip, (clip.x + x, base), *color);
                }
            }
            Op::Text {
                rect,
                text: line,
                font,
                color,
                align,
                baseline,
            } => {
                let clip = scale_rect(*rect, scale);
                let size = pixels(font.size) * scale as f32 / UNSCALED as f32;
                let line = Line::shape(text, line, font, size);
                let left = clip.x
                    + match align {
                        Align::Left => 0,
                        Align::Center => (clip.width - line.advance + 1).div_euclid(2),
                        Align::Right => clip.width - line.advance,
                    };
                let base = physical(rect.y + baseline, scale);
                line.blend(&mut pixmap, clip, (left, base), *color);
            }
        }
    }
    corners.close_all(&mut pixmap);
    let mut data = pixmap.take();
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Image {
        width,
        height,
        data,
    })
}

/// The glyph images of a line of text, and its width.
struct Line {
    glyphs: Vec<(i32, i32, usize, usize, bool, Vec<u8>)>,
    advance: i32,
}

impl Line {
    fn shape(text: &mut Text, line: &str, font: &Font, size: f32) -> Self {
        let mut glyphs = Vec::new();
        let advance = text.glyphs(line, font, size, |g| {
            let (colored, data) = match g.image {
                GlyphImage::Mask(data) => (false, data),
                GlyphImage::Color(data) => (true, data),
            };
            glyphs.push((g.x, g.y, g.width, g.height, colored, data.to_vec()));
        });
        Self { glyphs, advance }
    }

    /// Draws it from `left` with its baseline at `base`, inside `clip`.
    fn blend(&self, pixmap: &mut Pixmap, clip: Rect, (left, base): (i32, i32), color: Color) {
        for (x, y, w, h, colored, data) in &self.glyphs {
            let origin = (left + x, base + y);
            let source = if *colored {
                Source::Pixels(data)
            } else {
                Source::Mask(data, color)
            };
            blend(pixmap, clip, origin, (*w, *h), source);
        }
    }
}

/// Where the carets of `width` each go that stand under `from..to`: one at least, and as many as
/// come closest to filling it, each in the middle of its share.
fn carets(from: i32, to: i32, width: i32) -> impl Iterator<Item = i32> {
    let width = width.max(1);
    let span = (to - from).max(width);
    let count = ((span + width / 2) / width).max(1);
    (0..count).map(move |i| from + ((2 * i + 1) * span / count - width) / 2)
}

/// The side, in device pixels, at which an icon in `rect` is drawn.
pub fn icon_side(rect: Rect, scale: u32) -> u32 {
    let target = scale_rect(rect, scale);
    target.width.min(target.height).max(0).unsigned_abs()
}

/// Draws an icon into the middle of `target`, rendered at the device pixels it covers, so that it
/// stays sharp.
fn draw_icon(pixmap: &mut Pixmap, target: Rect, icon: impl FnOnce(u32) -> Option<Rc<Pixmap>>) {
    let side = target.width.min(target.height).max(0);
    if let Some(icon) = icon(side.unsigned_abs()) {
        pixmap.draw_pixmap(
            target.x + (target.width - side) / 2,
            target.y + (target.height - side) / 2,
            icon.as_ref().as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

/// Composites a rectangle of one colour over what is there, as `draw_pixmap` of a pixmap of
/// that colour would, without making one: a calendar of a year has some hundred boxes.
fn fill(pixmap: &mut Pixmap, rect: Rect, color: Color) {
    if color.a != 0 {
        fill_with(pixmap, rect, premultiplied(color));
    }
}

/// `color` premultiplied and rounded by tiny-skia itself.
fn premultiplied(color: Color) -> [u8; 4] {
    let mut pixel = [0; 4];
    if let Some(mut one) = Pixmap::new(1, 1) {
        one.fill(tiny_skia::Color::from_rgba8(
            color.r, color.g, color.b, color.a,
        ));
        pixel.copy_from_slice(one.data());
    }
    pixel
}

/// All of `rect` but the squares of side `radius` in its corners, in three parts.
fn without_corners(rect: Rect, radius: i32) -> [Rect; 3] {
    let between = Rect {
        y: rect.y + radius,
        height: rect.height - 2 * radius,
        width: radius,
        ..rect
    };
    [
        Rect {
            x: rect.x + radius,
            width: rect.width - 2 * radius,
            ..rect
        },
        between,
        Rect {
            x: rect.x + rect.width - radius,
            ..between
        },
    ]
}

/// What two rectangles share; without a size if nothing.
fn overlap(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    Rect {
        x,
        y,
        width: ((a.x + a.width).min(b.x + b.width) - x).max(0),
        height: ((a.y + a.height).min(b.y + b.height) - y).max(0),
    }
}

/// [`fill`] with a premultiplied colour.
fn fill_with(pixmap: &mut Pixmap, rect: Rect, source: [u8; 4]) {
    if source[3] == 0 || rect.width <= 0 || rect.height <= 0 {
        return;
    }
    let (image_width, image_height) = (pixmap.width() as i32, pixmap.height() as i32);
    let left = rect.x.clamp(0, image_width);
    let right = rect.x.saturating_add(rect.width).clamp(left, image_width);
    let top = rect.y.clamp(0, image_height);
    let bottom = rect.y.saturating_add(rect.height).clamp(top, image_height);
    let keep = u16::from(255 - source[3]);
    let data = pixmap.data_mut();
    for y in top..bottom {
        let start = (y * image_width + left) as usize * 4;
        let end = (y * image_width + right) as usize * 4;
        let pixels = data[start..end].as_chunks_mut::<4>().0;
        if keep == 0 {
            pixels.fill(source);
            continue;
        }
        for pixel in pixels {
            // Rounded division by 255, as tiny-skia blends a pixmap.
            *pixel = std::array::from_fn(|i| {
                let kept = (u16::from(pixel[i]) * keep + 127) / 255;
                (u16::from(source[i]) + kept).min(255) as u8
            });
        }
    }
}

/// What a glyph is made of.
enum Source<'a> {
    /// A colour through a coverage mask.
    Mask(&'a [u8], Color),
    /// RGBA with straight alpha.
    Pixels(&'a [u8]),
}

/// Composites a glyph image within `clip`.
fn blend(
    pixmap: &mut Pixmap,
    clip: Rect,
    (left, top): (i32, i32),
    (width, height): (usize, usize),
    source: Source<'_>,
) {
    let (image_width, image_height) = (pixmap.width() as i32, pixmap.height() as i32);
    let data = pixmap.data_mut();
    // Rounded division by 255.
    let mul = |a: u32, b: u32| (a * b + 127) / 255;
    for row in 0..height {
        for column in 0..width {
            let at = row * width + column;
            let (rgb, alpha) = match source {
                Source::Mask(coverage, color) => {
                    let cover = coverage.get(at).map_or(0, |c| u32::from(*c));
                    ([color.r, color.g, color.b], mul(cover, u32::from(color.a)))
                }
                Source::Pixels(pixels) => match pixels.get(at * 4..at * 4 + 4) {
                    Some(&[r, g, b, a]) => ([r, g, b], u32::from(a)),
                    _ => ([0; 3], 0),
                },
            };
            let (x, y) = (left + column as i32, top + row as i32);
            let outside = x < 0 || y < 0 || x >= image_width || y >= image_height;
            if alpha == 0 || outside || !clip.contains(f64::from(x), f64::from(y)) {
                continue;
            }
            let start = (y * image_width + x) as usize * 4;
            let source = [rgb[0], rgb[1], rgb[2], 255];
            for (dest, source) in data[start..start + 4].iter_mut().zip(source) {
                let over = mul(u32::from(source), alpha) + mul(u32::from(*dest), 255 - alpha);
                *dest = over.min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn carets_fill_what_they_mark() {
        let at = |from, to, width| super::carets(from, to, width).collect::<Vec<_>>();
        // As many as the columns of a line in a font of fixed width, under each.
        assert_eq!(at(16, 40, 8), [16, 24, 32]);
        // Under a character that is drawn wider, spread over it.
        assert_eq!(at(0, 13, 8), [-1, 5]);
        // One at least, under something narrow or of no width.
        assert_eq!(at(8, 8, 8), [8]);
        assert_eq!(at(8, 11, 8), [8]);
    }

    #[test]
    fn carets_are_drawn_where_they_are_asked_for_in_physical_pixels() {
        use super::*;

        let mut text = Text::default();
        let font = Font {
            family: "monospace".to_owned(),
            size: 10.0,
        };
        for scale in [120, 150, 180] {
            let size = pixels(font.size) * scale as f32 / 120.0;
            let cell = text.glyphs("^", &font, size, |_| {});
            let carets = Op::Carets {
                rect: Rect {
                    x: 3,
                    y: 0,
                    width: 200,
                    height: 20,
                },
                from: 5 * cell,
                to: 8 * cell,
                font: font.clone(),
                color: Color::rgb(0xff0000, 100),
                baseline: 14,
            };
            let icons = &mut Icons::new("");
            let image = paint(&[carets], 210, 20, scale, &mut text, icons).unwrap();
            let inked: Vec<i32> = image
                .data
                .chunks(4)
                .enumerate()
                .filter(|(_, pixel)| pixel[3] > 0)
                .map(|(n, _)| (n as u32 % image.width) as i32)
                .collect();
            let left = physical(3, scale);
            let first = inked.iter().min().expect("carets") - left;
            let last = inked.iter().max().expect("carets") - left;
            assert!(first >= 5 * cell && first < 6 * cell, "{first} {cell}");
            assert!(last >= 7 * cell && last < 8 * cell, "{last} {cell}");
        }
    }

    #[test]
    fn a_fill_is_what_drawing_a_pixmap_of_the_colour_gives() {
        // Every value below, at many opacities above, partly outside the image.
        let mut under = tiny_skia::Pixmap::new(256, 3).unwrap();
        for (n, pixel) in under.data_mut().chunks_mut(4).enumerate() {
            let v = n as u8;
            pixel.copy_from_slice(&[v, v / 2, v / 3, v]);
        }
        let rect = Rect {
            x: -3,
            y: 1,
            width: 300,
            height: 7,
        };
        for a in (0..=255).step_by(1) {
            for c in [0u8, 1, 77, 128, 200, 254, 255] {
                let color = Color {
                    r: c,
                    g: 255 - c,
                    b: c / 2,
                    a,
                };
                let mut drawn = under.clone();
                let mut patch = tiny_skia::Pixmap::new(300, 7).unwrap();
                patch.fill(tiny_skia::Color::from_rgba8(
                    color.r, color.g, color.b, color.a,
                ));
                drawn.draw_pixmap(
                    rect.x,
                    rect.y,
                    patch.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
                let mut filled = under.clone();
                fill(&mut filled, rect, color);
                let differs = filled
                    .data()
                    .iter()
                    .zip(drawn.data())
                    .position(|(a, b)| a != b);
                assert!(
                    differs.is_none(),
                    "{color:?} {differs:?} {:?} {:?} {:?}",
                    differs.map(|i| filled.data()[i]),
                    differs.map(|i| drawn.data()[i]),
                    differs.map(|i| under.data()[i])
                );
            }
        }
    }

    use super::*;
    use crate::style::Paint;

    fn no_icons() -> Icons {
        Icons::with_dirs("none", Default::default())
    }

    #[test]
    fn pixels_from_an_item_are_scaled_to_the_cell() {
        let image = Rc::new(crate::tray::Image {
            width: 2,
            height: 2,
            rgba: [10, 20, 30, 255].repeat(4),
        });
        let scene = [Op::Image {
            rect: Rect {
                x: 1,
                y: 1,
                width: 4,
                height: 4,
            },
            picture: Picture::Pixels(image),
            adjust: Default::default(),
            color: Default::default(),
        }];
        for scale in [120, 180] {
            let mut icons = no_icons();
            let painted = paint(&scene, 6, 6, scale, &mut Text::default(), &mut icons).unwrap();
            let inside = physical(3, scale) as u32;
            assert_eq!(
                pixel(&painted, inside, inside),
                [30, 20, 10, 255],
                "{scale}"
            );
            assert_eq!(pixel(&painted, 0, 0)[3], 0, "{scale}");
        }
    }

    #[test]
    fn an_icon_covers_its_device_pixels() {
        let scene = [Op::Icon {
            rect: Rect {
                x: 2,
                y: 2,
                width: 8,
                height: 8,
            },
            name: "".into(),
            adjust: Default::default(),
            color: Default::default(),
        }];
        for scale in [120, 150, 240] {
            let mut icons = no_icons();
            let image = paint(&scene, 12, 12, scale, &mut Text::default(), &mut icons).unwrap();
            // the placeholder has a margin of an eighth
            let side = physical(8, scale) as u32;
            let at = physical(2, scale) as u32 + side / 8;
            assert_eq!(pixel(&image, at, at)[3], 255, "{scale}");
            assert_eq!(pixel(&image, at - 1, at - 1)[3], 0, "{scale}");
        }
    }

    fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * image.width + x) * 4) as usize;
        image.data[start..start + 4].try_into().unwrap()
    }

    #[test]
    fn lengths_round_half_up() {
        assert_eq!(physical(42, 120), 42);
        assert_eq!(physical(42, 150), 53); // 52.5
        assert_eq!(physical(1, 180), 2); // 1.5
        assert_eq!(physical(42, 240), 84);
    }

    #[test]
    fn a_box_has_a_sharp_border_at_every_scale() {
        let scene = [Op::Box {
            rect: Rect {
                x: 0,
                y: 2,
                width: 10,
                height: 8,
            },
            paint: Paint {
                fill: Color::rgb(0x0000ff, 100),
                border: Color::rgb(0xff0000, 100),
            },
            border_width: 1,
            radius: 0,
        }];
        let red = [0, 0, 255, 255];
        let blue = [255, 0, 0, 255];
        for (scale, border) in [(120, 1), (150, 1), (180, 2), (240, 2)] {
            let image =
                paint(&scene, 10, 10, scale, &mut Text::default(), &mut no_icons()).unwrap();
            let top = physical(2, scale) as u32;
            assert_eq!(image.width, physical(10, scale) as u32);
            assert_eq!(pixel(&image, 0, top - 1), [0; 4], "{scale}");
            for x in 0..border {
                assert_eq!(pixel(&image, x, top + 4), red, "{scale}");
                assert_eq!(pixel(&image, image.width - 1 - x, top + 4), red, "{scale}");
                assert_eq!(pixel(&image, 4, top + x), red, "{scale}");
                assert_eq!(pixel(&image, 4, image.height - 1 - x), red, "{scale}");
            }
            assert_eq!(pixel(&image, border, top + border), blue, "{scale}");
        }
    }

    #[test]
    fn colours_are_premultiplied() {
        let scene = [Op::Box {
            rect: Rect {
                x: 0,
                y: 0,
                width: 3,
                height: 3,
            },
            paint: Paint {
                fill: Color::rgb(0x808080, 50),
                border: Color::TRANSPARENT,
            },
            border_width: 0,
            radius: 0,
        }];
        let image = paint(
            &scene,
            3,
            3,
            UNSCALED,
            &mut Text::default(),
            &mut no_icons(),
        )
        .unwrap();
        assert_eq!(pixel(&image, 1, 1), [64, 64, 64, 128]);
    }

    #[test]
    fn nothing_to_draw_on() {
        assert!(paint(&[], 0, 10, UNSCALED, &mut Text::default(), &mut no_icons()).is_none());
        assert!(
            paint(
                &[],
                16384,
                16384,
                UNSCALED,
                &mut Text::default(),
                &mut no_icons()
            )
            .is_none()
        );
    }
}

#[cfg(test)]
mod round {
    use super::*;
    use crate::style::Paint;

    fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn boxed(rect: Rect, radius: u32, border_width: u32, fill: Color, border: Color) -> Op {
        Op::Box {
            rect,
            paint: Paint { fill, border },
            border_width,
            radius,
        }
    }

    fn drawn(scene: &[Op], (width, height): (i32, i32), scale: u32) -> Image {
        let mut icons = Icons::with_dirs("none", Default::default());
        paint(
            scene,
            width,
            height,
            scale,
            &mut Text::default(),
            &mut icons,
        )
        .unwrap()
    }

    fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * image.width + x) * 4) as usize;
        image.data[start..start + 4].try_into().unwrap()
    }

    fn pixels(image: &Image) -> impl Iterator<Item = (u32, u32, [u8; 4])> {
        (0..image.height)
            .flat_map(move |y| (0..image.width).map(move |x| (x, y, pixel(image, x, y))))
    }

    const WHITE: Color = Color::rgb(0xffffff, 100);
    const FILL: Color = Color::rgb(0x2060a0, 60);
    const LINE: Color = Color::rgb(0xe08010, 40);
    const SCALES: [u32; 4] = [120, 150, 180, 240];

    #[test]
    fn the_four_corners_are_alike() {
        for scale in SCALES {
            for (width, height) in [(40, 30), (41, 31), (16, 60)] {
                for (radius, border) in [(1, 0), (4, 1), (8, 3), (30, 1), (3, 5)] {
                    let all = rect(0, 0, width, height);
                    let scene = [boxed(all, radius, border, FILL, LINE)];
                    let image = drawn(&scene, (width, height), scale);
                    for (x, y, colour) in pixels(&image) {
                        let across = pixel(&image, image.width - 1 - x, y);
                        let down = pixel(&image, x, image.height - 1 - y);
                        assert_eq!(colour, across, "{scale} {radius} {border} {x},{y}");
                        assert_eq!(colour, down, "{scale} {radius} {border} {x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_corner_is_cut_and_the_straight_parts_are_as_before() {
        for scale in SCALES {
            let all = rect(0, 0, 40, 30);
            let square = drawn(&[boxed(all, 0, 1, FILL, LINE)], (40, 30), scale);
            let round = drawn(&[boxed(all, 8, 1, FILL, LINE)], (40, 30), scale);
            let radius = physical(8, scale) as u32;
            let mut partly = 0;
            for (x, y, colour) in pixels(&round) {
                let near = |at: u32, side: u32| at < radius || at >= side - radius;
                if near(x, round.width) && near(y, round.height) {
                    partly += u32::from(colour != [0; 4] && colour != pixel(&square, x, y));
                } else {
                    assert_eq!(colour, pixel(&square, x, y), "{scale} {x},{y}");
                }
            }
            assert_eq!(pixel(&round, 0, 0), [0; 4]);
            assert!(partly > radius, "{scale}: anti-aliased");
        }
    }

    /// Border and fill are blended once: what they give is exactly what the coverage of the two
    /// curves says, each drawn alone.
    #[test]
    fn a_see_through_border_meets_a_see_through_fill_without_a_seam() {
        for scale in [120, 240] {
            for (radius, border) in [(8, 1), (8, 3), (30, 1)] {
                let all = rect(0, 0, 64, 64);
                let inside = all.inset(border as i32, border as i32);
                let none = Color::TRANSPARENT;
                let outer = drawn(&[boxed(all, radius, 0, WHITE, none)], (64, 64), scale);
                let inner = drawn(
                    &[boxed(inside, radius - border, 0, WHITE, none)],
                    (64, 64),
                    scale,
                );
                let both = drawn(&[boxed(all, radius, border, FILL, LINE)], (64, 64), scale);
                // A colour as BGRA premultiplied, as the image holds it.
                let held = |color| {
                    let [r, g, b, a] = premultiplied(color);
                    [b, g, r, a]
                };
                let (fill, line) = (held(FILL), held(LINE));
                for (x, y, colour) in pixels(&both) {
                    let co = u32::from(pixel(&outer, x, y)[3]);
                    let ci = u32::from(pixel(&inner, x, y)[3]).min(co);
                    let expected: [u8; 4] = std::array::from_fn(|i| {
                        ((u32::from(fill[i]) * ci + u32::from(line[i]) * (co - ci) + 127) / 255)
                            as u8
                    });
                    assert_eq!(colour, expected, "{scale} {radius} {border} {x},{y}");
                }
                // And with one colour for both, the border is not to be seen at all.
                let one = drawn(&[boxed(all, radius, border, FILL, FILL)], (64, 64), scale);
                let flat = drawn(&[boxed(all, radius, 0, FILL, none)], (64, 64), scale);
                assert!(one.data == flat.data, "{scale} {radius} {border}");
            }
        }
    }

    #[test]
    fn a_radius_over_half_the_side_makes_a_round_end() {
        for scale in SCALES {
            for size in [(40, 20), (20, 40), (21, 45)] {
                let all = rect(0, 0, size.0, size.1);
                let half = (physical(size.0.min(size.1), scale) / 2) as u32;
                let large = drawn(&[boxed(all, 100, 1, FILL, LINE)], size, scale);
                let outer = boxed(all, 1000, 1, FILL, LINE);
                assert!(large.data == drawn(&[outer], size, scale).data);
                assert_eq!(pixel(&large, 0, 0), [0; 4]);
                // The middle of the short sides still reaches the edge.
                let middle = match size.0 < size.1 {
                    true => pixel(&large, half, 0),
                    false => pixel(&large, 0, half),
                };
                assert!(middle[3] > 0, "{scale} {size:?}");
            }
        }
    }

    /// A box of 40 by 30 with a flat white one over the whole of its inside.
    fn filled(radius: u32, border: u32) -> [Op; 2] {
        let all = rect(0, 0, 40, 30);
        let inside = all.inset(border as i32, border as i32);
        [
            boxed(all, radius, border, FILL, LINE),
            boxed(inside, 0, 0, WHITE, WHITE),
        ]
    }

    #[test]
    fn content_does_not_stick_out_of_round_corners() {
        for scale in SCALES {
            for (radius, border) in [(8, 1), (15, 3), (2, 4)] {
                let scene = filled(radius, border);
                let both = drawn(&scene, (40, 30), scale);
                let alone = drawn(&scene[..1], (40, 30), scale);
                // Over the corner the box is as without its content.
                // The border, and where the curve is wider than it, the first pixel inside.
                let border_pixels = physical(border as i32, scale).max(1) as u32;
                for x in 0..border_pixels + u32::from(radius > border) {
                    assert_eq!(pixel(&both, x, x), pixel(&alone, x, x), "{scale} {radius}");
                }
                if radius < border {
                    let at = border_pixels;
                    assert_eq!(pixel(&both, at, at), [255; 4], "{scale} square inside");
                }
                // The middle and the middle of each side are the content's.
                let (width, height) = (both.width, both.height);
                for (x, y) in [
                    (width / 2, height / 2),
                    (width / 2, height - 2 - border_pixels),
                    (border_pixels + 1, height / 2),
                ] {
                    assert_eq!(pixel(&both, x, y), [255; 4], "{scale} {radius} {x},{y}");
                }
            }
        }
    }

    #[test]
    fn content_after_content_in_the_middle_is_still_kept_in() {
        let background = boxed(rect(0, 0, 30, 30), 10, 0, FILL, LINE);
        let middle = boxed(rect(12, 12, 4, 4), 0, 0, WHITE, WHITE);
        let corner = boxed(rect(0, 0, 8, 8), 0, 0, WHITE, WHITE);
        let image = drawn(&[background, middle, corner], (30, 30), 120);
        assert_eq!(pixel(&image, 0, 0), [0; 4]);
        assert_eq!(pixel(&image, 7, 7), [255; 4]);
        assert_eq!(pixel(&image, 13, 13), [255; 4]);
    }

    #[test]
    fn a_box_in_a_box_keeps_inside_both() {
        let all = rect(0, 0, 40, 40);
        let scene = [
            boxed(all, 20, 0, FILL, LINE),
            boxed(rect(0, 0, 39, 39), 2, 0, WHITE, WHITE),
            boxed(rect(0, 0, 10, 10), 0, 0, LINE, LINE),
            // Outside the second again, but still in the first.
            boxed(rect(30, 30, 10, 10), 0, 0, WHITE, WHITE),
        ];
        let image = drawn(&scene, (40, 40), 120);
        assert_eq!(pixel(&image, 0, 0), [0; 4]);
        assert_eq!(pixel(&image, 39, 39), [0; 4]);
        assert_eq!(pixel(&image, 20, 20), [255; 4]);
    }

    #[test]
    fn what_is_on_a_box_and_not_in_it_is_not_cut() {
        let cell = rect(4, 4, 16, 16);
        let flat = boxed(cell, 0, 0, WHITE, WHITE);
        // on exactly its rectangle
        let image = drawn(
            &[boxed(cell, 8, 0, FILL, LINE), flat.clone()],
            (24, 24),
            120,
        );
        assert_eq!(pixel(&image, 4, 4), [255; 4]);
        // beside it, over its corner
        let beside = boxed(rect(0, 0, 8, 8), 0, 0, WHITE, WHITE);
        let image = drawn(&[boxed(cell, 8, 0, FILL, LINE), beside], (24, 24), 120);
        assert_eq!(pixel(&image, 4, 4), [255; 4]);
        // in a box with nothing to see
        let nothing = Color::TRANSPARENT;
        let smaller = boxed(rect(4, 4, 8, 8), 0, 0, WHITE, WHITE);
        let image = drawn(
            &[boxed(cell, 8, 1, nothing, nothing), smaller],
            (24, 24),
            120,
        );
        assert_eq!(pixel(&image, 4, 4), [255; 4]);
    }

    #[test]
    fn everything_on_a_surface_stays_in_its_background_but_the_sign() {
        let background = boxed(rect(0, 0, 30, 30), 15, 0, FILL, LINE);
        let over = boxed(rect(-2, -2, 12, 12), 0, 0, WHITE, WHITE);
        let image = drawn(&[background.clone(), over], (30, 30), 120);
        assert_eq!(pixel(&image, 0, 0), [0; 4]);
        assert_eq!(pixel(&image, 7, 7), [255; 4]);
        let sign = Op::Symbol {
            rect: rect(0, 0, 30, 30),
            symbol: Symbol::Alert { mark: WHITE },
            color: WHITE,
        };
        let without = drawn(std::slice::from_ref(&sign), (30, 30), 120);
        let with = drawn(&[background, sign], (30, 30), 120);
        for (x, y, colour) in pixels(&without) {
            if colour[3] == 255 {
                assert_eq!(pixel(&with, x, y), colour, "{x},{y}");
            }
        }
    }
}
