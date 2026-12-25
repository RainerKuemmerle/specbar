//! Image files to pixels of a wanted size. The files are untrusted: their bytes and pixels are
//! bounded, and a bad one is an error, never a panic.

use std::io::Cursor;
use std::path::Path;

use resvg::{tiny_skia, usvg};

use super::helper::Helper;
use crate::style::Color;

const MAX_FILE: u64 = 4 << 20;
pub(super) const MAX_SVG: u64 = 1 << 20;
/// The largest width and height of a PNG.
const MAX_SIDE: u32 = 2048;
/// Enough for any icon. usvg recurses over nesting and references.
const MAX_ELEMENTS: usize = 10_000;
/// The deepest nesting of elements in an icon.
const MAX_DEPTH: u32 = 64;
/// Reserved, not used unless needed.
const STACK: usize = 64 << 20;

/// What the classes of a symbolic icon are painted with, to be found again in the pixels, and the
/// colours they get, which are Adwaita's.
const CLASSES: [(&str, [u8; 3], [u8; 3]); 3] = [
    ("warning", [0xff, 0, 0], [0xff, 0x78, 0x00]),
    ("error", [0, 0xff, 0], [0xe0, 0x1b, 0x24]),
    ("success", [0, 0, 0xff], [0x33, 0xd1, 0x7a]),
];

/// Decodes the file into a square of `px` pixels of straight RGBA. The image keeps its aspect
/// ratio and is centred. With `color`, it is a symbolic icon: a shape to be drawn in that colour.
/// With `helper`, an SVG is drawn by it.
pub fn load(
    path: &Path,
    px: u32,
    color: Option<Color>,
    helper: Option<&mut Helper>,
) -> Result<Vec<u8>, String> {
    let data = crate::file::read(path, MAX_FILE).map_err(|e| e.to_string())?;
    let mut rgba = if data.starts_with(b"\x89PNG") {
        png(&data, px)
    } else {
        match helper {
            Some(helper) => {
                acceptable(&data)?;
                helper.render(&data, px, color.is_some())
            }
            None => svg(&data, px, color.is_some()),
        }
    }?;
    if let Some(color) = color {
        recolor(&mut rgba, color);
    }
    Ok(rgba)
}

fn markers() -> String {
    CLASSES
        .map(|(class, [r, g, b], _)| {
            format!(".{class} {{ fill: #{r:02x}{g:02x}{b:02x} !important }}")
        })
        .concat()
}

/// Every pixel gets `color`, or that of its class, and keeps its own transparency.
fn recolor(rgba: &mut [u8], color: Color) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let [r, g, b, a] = pixel;
        let class = CLASSES.iter().find(|(_, marker, _)| {
            // Premultiplying and back costs a little of a faint pixel's colour.
            [*r, *g, *b]
                .iter()
                .zip(marker)
                .all(|(have, want)| have.abs_diff(*want) <= 0x20)
        });
        [*r, *g, *b] = class.map_or([color.r, color.g, color.b], |(_, _, shown)| *shown);
        *a = ((u16::from(*a) * u16::from(color.a) + 127) / 255) as u8;
    }
}

pub(super) fn png(data: &[u8], px: u32) -> Result<Vec<u8>, String> {
    let text = |e: png::DecodingError| e.to_string();
    let limits = png::Limits { bytes: 32 << 20 };
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(data), limits);
    // Eight bits per channel, with alpha.
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA,
    );
    let header = decoder.read_header_info().map_err(text)?;
    let (width, height) = (header.width, header.height);
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!("{width} x {height} pixels are not an icon"));
    }
    let mut reader = decoder.read_info().map_err(text)?;
    let size = reader.output_buffer_size().ok_or("too large")?;
    let mut buffer = vec![0; size];
    let frame = reader.next_frame(&mut buffer).map_err(text)?;
    buffer.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::GrayscaleAlpha => buffer
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        other => return Err(format!("unexpected pixels: {other:?}")),
    };
    Ok(fit(&rgba, (width, height), px))
}

/// Refuses what no icon is, before anything is parsed.
fn acceptable(data: &[u8]) -> Result<(), String> {
    // usvg would inflate it without a limit.
    if data.starts_with(&[0x1f, 0x8b]) {
        return Err("compressed SVG is not supported".to_owned());
    }
    if data.len() as u64 > MAX_SVG || data.iter().filter(|b| **b == b'<').count() > MAX_ELEMENTS {
        return Err("too large for an icon".to_owned());
    }
    Ok(())
}

/// Draws an SVG here and now, for which there is no limit in time: only for the files of
/// installed themes, and for the helper.
pub(super) fn svg(data: &[u8], px: u32, symbolic: bool) -> Result<Vec<u8>, String> {
    acceptable(data)?;
    let sheet = symbolic.then(markers);
    // A thread for its deep stack, which also turns a panic into an error.
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, || render(data, px, sheet))
            .map_err(|e| e.to_string())?;
        thread.join().map_err(|_| "cannot render".to_owned())?
    })
}

fn render(data: &[u8], px: u32, style_sheet: Option<String>) -> Result<Vec<u8>, String> {
    // No image in an icon is followed to another file or data.
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    let options = usvg::Options {
        max_depth: MAX_DEPTH,
        style_sheet,
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_data(data, &options, &resolvers).map_err(|e| e.to_string())?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    let offset = |side: f32| (px as f32 - side * scale) / 2.0;
    let transform = tiny_skia::Transform::from_row(
        scale,
        0.0,
        0.0,
        scale,
        offset(size.width()),
        offset(size.height()),
    );
    let mut pixmap = tiny_skia::Pixmap::new(px, px).ok_or("no pixels")?;
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(pixmap.take_demultiplied())
}

/// Scales straight RGBA to fit a square of `px`: area averaging down, bilinear up. Colours are
/// weighted by their alpha, so that transparent pixels do not darken the edges.
pub(super) fn fit(rgba: &[u8], (width, height): (u32, u32), px: u32) -> Vec<u8> {
    if (width, height) == (px, px) {
        return rgba.to_vec();
    }
    let longer = u64::from(width.max(height));
    let side = |s: u32| ((u64::from(s) * u64::from(px) + longer / 2) / longer).max(1) as u32;
    let (w, h) = (side(width), side(height));
    let (columns, rows) = (weights(width, w), weights(height, h));
    let mut out = vec![0; (px * px * 4) as usize];
    let (left, top) = ((px - w) / 2, (px - h) / 2);
    for (y, row) in rows.iter().enumerate() {
        for (x, column) in columns.iter().enumerate() {
            let mut sum = [0.0f32; 4];
            for &(source_y, weight_y) in row {
                for &(source_x, weight_x) in column {
                    let start = (source_y * width as usize + source_x) * 4;
                    let p = &rgba[start..start + 4];
                    let weight = weight_x * weight_y * f32::from(p[3]);
                    for channel in 0..3 {
                        sum[channel] += f32::from(p[channel]) * weight;
                    }
                    sum[3] += weight;
                }
            }
            if sum[3] > 0.0 {
                let start = (((top as usize + y) * px as usize) + left as usize + x) * 4;
                for channel in 0..3 {
                    out[start + channel] = (sum[channel] / sum[3] + 0.5) as u8;
                }
                out[start + 3] = (sum[3] + 0.5) as u8;
            }
        }
    }
    out
}

/// For each of `to` pixels, the pixels of `from` it takes, with weights that add up to one.
fn weights(from: u32, to: u32) -> Vec<Vec<(usize, f32)>> {
    let step = from as f32 / to as f32;
    let last = from as usize - 1;
    (0..to)
        .map(|i| {
            if step > 1.0 {
                let (start, end) = (i as f32 * step, (i + 1) as f32 * step);
                (start as usize..=(end.ceil() as usize - 1).min(last))
                    .map(|s| {
                        let covered = end.min(s as f32 + 1.0) - start.max(s as f32);
                        (s, covered.max(0.0) / step)
                    })
                    .collect()
            } else {
                let centre = ((i as f32 + 0.5) * step - 0.5).clamp(0.0, last as f32);
                let low = centre as usize;
                let part = centre - low as f32;
                vec![(low, 1.0 - part), ((low + 1).min(last), part)]
            }
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::icons::theme::tests::Temp;

    pub(crate) fn encode(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(data)
            .unwrap();
        out
    }

    fn at(image: &[u8], px: usize, x: usize, y: usize) -> [u8; 4] {
        image[(y * px + x) * 4..][..4].try_into().unwrap()
    }

    fn load_bytes(data: &[u8], px: u32) -> Result<Vec<u8>, String> {
        let temp = Temp::new(&format!("decode-{:?}", std::thread::current().id()));
        load(&temp.write("icon", data), px, None, None)
    }

    #[test]
    fn png_of_every_colour_type_becomes_rgba() {
        let red = encode(1, 1, png::ColorType::Rgb, &[255, 0, 0]);
        assert_eq!(load_bytes(&red, 1).unwrap(), [255, 0, 0, 255]);
        let grey = encode(1, 1, png::ColorType::Grayscale, &[7]);
        assert_eq!(load_bytes(&grey, 1).unwrap(), [7, 7, 7, 255]);
        let clear = encode(1, 1, png::ColorType::GrayscaleAlpha, &[7, 9]);
        assert_eq!(load_bytes(&clear, 1).unwrap(), [7, 7, 7, 9]);
    }

    #[test]
    fn scaling_averages_by_alpha_and_keeps_the_aspect() {
        // Half opaque white, half transparent black: white at half opacity, not grey.
        let data = [255, 255, 255, 255, 0, 0, 0, 0];
        let image = load_bytes(&encode(2, 1, png::ColorType::Rgba, &data), 4).unwrap();
        assert_eq!(image.len(), 64);
        assert_eq!(at(&image, 4, 0, 0), [0; 4], "above the image");
        assert_eq!(at(&image, 4, 0, 1), [255; 4]);
        assert_eq!(at(&image, 4, 3, 2), [0; 4]);
        let wide = encode(4, 4, png::ColorType::Rgba, &data.repeat(8));
        let image = load_bytes(&wide, 1).unwrap();
        assert_eq!(image, [255, 255, 255, 128]);
    }

    #[test]
    fn svg_is_rendered_at_the_size() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8">
            <rect width="4" height="8" fill="#ff0000"/></svg>"##;
        for px in [24, 30] {
            let image = load_bytes(svg, px).unwrap();
            let px = px as usize;
            assert_eq!(image.len(), px * px * 4);
            assert_eq!(at(&image, px, 0, 0), [255, 0, 0, 255]);
            assert_eq!(at(&image, px, px / 2 - 1, px - 1), [255, 0, 0, 255]);
            assert_eq!(at(&image, px, px / 2, 0), [0; 4]);
        }
    }

    #[test]
    fn an_svg_reads_no_other_file() {
        let temp = Temp::new("href");
        let other = temp.write(
            "other.svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1">
                <rect width="1" height="1" fill="#00ff00"/></svg>"##,
        );
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1">
               <image width="1" height="1" href="{}"/></svg>"#,
            other.display()
        );
        assert_eq!(
            load(&temp.write("icon.svg", svg), 1, None, None).unwrap(),
            [0; 4]
        );
    }

    #[test]
    fn hostile_input_is_an_error_or_harmless() {
        let good = encode(4, 4, png::ColorType::Rgba, &[0; 64]);
        for bad in [
            &b""[..],
            b"not an image",
            b"<svg",
            b"\x89PNG\r\n\x1a\n",
            &good[..good.len() / 2],
            &[0x1f, 0x8b, 8, 0],
        ] {
            assert!(load_bytes(bad, 24).is_err(), "{bad:?}");
        }
        // A header that claims far more pixels than any icon.
        let huge = encode(4096, 1, png::ColorType::Grayscale, &[0; 4096]);
        assert!(load_bytes(&huge, 24).is_err());
        let many = format!("<svg>{}</svg>", "<g/>".repeat(MAX_ELEMENTS));
        assert!(load_bytes(many.as_bytes(), 24).is_err());
        assert!(load(Path::new("/dev/zero"), 24, None, None).is_err());
    }

    #[test]
    fn deep_nesting_and_long_reference_chains_do_not_overflow() {
        let open = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1">"#;
        let n = MAX_ELEMENTS / 2 - 10;
        let nested = format!("{open}{}{}</svg>", "<g>".repeat(n), "</g>".repeat(n));
        let _ = load_bytes(nested.as_bytes(), 24);
        let chain: String = (0..MAX_ELEMENTS - 10)
            .map(|i| format!(r##"<use id="u{i}" href="#u{}"/>"##, i + 1))
            .collect();
        let _ = load_bytes(format!("{open}{chain}</svg>").as_bytes(), 24);
        let clips: String = (0..MAX_ELEMENTS / 3)
            .map(|i| {
                format!(
                    r##"<clipPath id="c{i}" clip-path="url(#c{})"><rect width="1" height="1"/></clipPath>"##,
                    i + 1
                )
            })
            .collect();
        let user = r##"<rect width="1" height="1" clip-path="url(#c0)"/>"##;
        let _ = load_bytes(format!("{open}{clips}{user}</svg>").as_bytes(), 24);
    }

    #[test]
    fn a_symbolic_icon_takes_the_colour_and_keeps_its_classes() {
        let temp = Temp::new("recolour");
        // Four columns: plain by attribute, plain by style, a class, a faint class.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">
            <path d="M0 0h1v4h-1z" fill="#2e3436"/>
            <path d="M1 0h1v4h-1z" style="fill:#2e3436;opacity:0.5"/>
            <path class="warning" d="M2 0h1v4h-1z" style="fill:#2e3436"/>
            <path class="success" d="M3 0h1v4h-1z" fill="#33d17a" opacity="0.2"/></svg>"##;
        let color = Color::rgb(0x102030, 100);
        let out = load(&temp.write("a-symbolic.svg", svg), 4, Some(color), None).unwrap();
        let at = |x: usize| <[u8; 4]>::try_from(&out[x * 4..x * 4 + 4]).unwrap();
        assert_eq!(at(0), [0x10, 0x20, 0x30, 255]);
        assert_eq!(at(1)[..3], [0x10, 0x20, 0x30]);
        assert!((120..=135).contains(&at(1)[3]), "{:?}", at(1));
        assert_eq!(at(2), [0xff, 0x78, 0x00, 255]);
        assert_eq!(at(3)[..3], [0x33, 0xd1, 0x7a]);
        // The colour's own transparency counts too.
        let faint = Color::rgb(0x102030, 50);
        let out = load(&temp.write("a-symbolic.svg", svg), 4, Some(faint), None).unwrap();
        assert_eq!(out[3], 128);
    }
}
