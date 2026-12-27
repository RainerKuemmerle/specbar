//! The battery, the speaker, the sun and the cup, drawn by the bar where no installed font has the glyph that the
//! configuration names; the battery also where the configuration asks for the drawing.

use tiny_skia::{
    BlendMode, FillRule, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, Transform,
};

use crate::style::Color;

/// What is to be told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// Running on it, or full: filled to the percentage.
    Battery(u8),
    /// Filled likewise, with a bolt of the colour `sign` on it.
    Charging {
        percent: u8,
        sign: Color,
    },
    /// On mains, neither charging nor full: with a plug on it.
    Plugged {
        percent: u8,
        sign: Color,
    },
    /// Any of the three on its side, twice as wide as high, with the cap on the right. Made by
    /// [`Symbol::lying`], and measured by [`lying_size`].
    Lying {
        percent: u8,
        sign: Option<(Sign, Color)>,
    },
    /// With one to three waves.
    Speaker(u8),
    Muted,
    /// A bluetooth output, as headphones.
    Headphones,
    /// A microphone, crossed out if muted.
    Microphone(bool),
    /// The brightness.
    Sun,
    /// Keep-awake: a cup, with steam when it is on.
    Cup(bool),
    /// The sign that the configuration has a mistake: a triangle with an exclamation mark of
    /// the colour `mark`.
    Alert {
        mark: Color,
    },
    /// A media player that plays.
    Play,
    /// One that does not.
    Pause,
}

impl Symbol {
    /// The same battery on its side; any other symbol as it is.
    pub fn lying(self) -> Self {
        let (percent, sign) = match self {
            Self::Battery(percent) => (percent, None),
            Self::Charging { percent, sign } => (percent, Some((Sign::Bolt, sign))),
            Self::Plugged { percent, sign } => (percent, Some((Sign::Plug, sign))),
            other => return other,
        };
        Self::Lying { percent, sign }
    }
}

/// The width and height of a battery on its side, in the place of a line of text `line` high:
/// three quarters of the line and twice that, or less where `width` or `height` has less room.
pub fn lying_size(line: i32, (width, height): (i32, i32)) -> (i32, i32) {
    let high = ((line.max(0) * 3 + 2) / 4)
        .min(width / 2)
        .min(height)
        .max(0);
    (2 * high, high)
}

/// The side of the square that the shapes are written in.
const GRID: f32 = 16.0;

/// How much of the line a symbol takes, about as much as the glyph in its place.
const SHARE: f32 = 0.8;

/// Draws `symbol` in the middle of the given rectangle of `pixmap`, in physical pixels.
pub fn draw(pixmap: &mut Pixmap, (x, y, w, h): (i32, i32, i32, i32), symbol: Symbol, color: Color) {
    match symbol {
        // In whole pixels and of its own shape, not on the grid.
        Symbol::Battery(percent) => return battery(pixmap, (x, y, w, h), percent, color, None),
        Symbol::Charging { percent, sign } => {
            return battery(
                pixmap,
                (x, y, w, h),
                percent,
                color,
                Some((Sign::Bolt, sign)),
            );
        }
        Symbol::Plugged { percent, sign } => {
            return battery(
                pixmap,
                (x, y, w, h),
                percent,
                color,
                Some((Sign::Plug, sign)),
            );
        }
        Symbol::Lying { percent, sign } => {
            return lying(pixmap, (x, y, w, h), percent, color, sign);
        }
        Symbol::Alert { mark } => return alert(pixmap, (x, y, w, h), color, mark),
        _ => {}
    }
    let side = w.min(h).max(0) as f32 * SHARE;
    let scale = side / GRID;
    if scale <= 0.0 {
        return;
    }
    let place = Transform::from_scale(scale, scale).post_translate(
        x as f32 + (w as f32 - side) / 2.0,
        y as f32 + (h as f32 - side) / 2.0,
    );
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.r, color.g, color.b, color.a);
    paint.anti_alias = true;
    let (filled, stroked) = shapes(symbol);
    for path in filled {
        pixmap.fill_path(&path, &paint, FillRule::Winding, place, None);
    }
    let stroke = Stroke {
        width: 1.5,
        ..Stroke::default()
    };
    for path in stroked {
        pixmap.stroke_path(&path, &paint, &stroke, place, None);
    }
}

/// What lies on the battery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Bolt,
    Plug,
}

/// The outline of `sign` on a battery from `top` down, `height` high, in the middle of `side`
/// pixels from `start`, to which its width goes.
fn outline(sign: Sign, start: f32, side: f32, top: f32, height: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    let middle = start + side / 2.0;
    match sign {
        Sign::Bolt => {
            // In parts of the square's width and of the battery's height.
            let points = [
                (0.12, 0.10),
                (-0.20, 0.57),
                (-0.02, 0.57),
                (-0.12, 0.92),
                (0.20, 0.45),
                (0.02, 0.45),
            ];
            for (i, (x, y)) in points.into_iter().enumerate() {
                let (x, y) = (middle + x * side, top + y * height);
                if i == 0 {
                    path.move_to(x, y);
                } else {
                    path.line_to(x, y);
                }
            }
            path.close();
        }
        Sign::Plug => {
            // Two pins, a body and a cord, on whole pixels: it has to be told from the bolt
            // where the square is a dozen pixels.
            let pin = (side / 13.0).round().max(1.0);
            let width = (side * 0.34).floor() + (side - (side * 0.34).floor()).rem_euclid(2.0);
            let left = start + (side - width) / 2.0;
            let first = (top + height * 0.14).round();
            let body = (top + height * 0.38).round();
            let cord = (top + height * 0.66).round();
            let end = (top + height * 0.92).round();
            // The body stands out past the pins where there is room for that.
            let lip = (pin / 2.0).floor();
            let thin = pin + (side - pin).rem_euclid(2.0);
            for (x, y, w, h) in [
                (left, first, pin, body - first),
                (left + width - pin, first, pin, body - first),
                (left - lip, body, width + 2.0 * lip, cord - body),
                (start + (side - thin) / 2.0, cord, thin, end - cord),
            ] {
                path.push_rect(Rect::from_xywh(x, y, w, h)?);
            }
        }
    }
    path.finish()
}

/// A triangle as large as the rectangle allows, row by row in whole pixels, with an
/// exclamation mark on it.
fn alert(pixmap: &mut Pixmap, (x, y, w, h): (i32, i32, i32, i32), color: Color, mark: Color) {
    let side = w.min(h);
    if side < 3 {
        return;
    }
    let paint = |c: Color| {
        let mut paint = Paint::default();
        paint.set_color_rgba8(c.r, c.g, c.b, c.a);
        paint.anti_alias = false;
        paint
    };
    let (left, top) = (x + (w - side) / 2, y + (h - side) / 2);
    let tip = 2 - side % 2;
    let mut row = |from: i32, width: i32, down: i32, color: Color| {
        fill_rect(
            pixmap,
            from as f32,
            (top + down) as f32,
            width as f32,
            1.0,
            &paint(color),
        );
    };
    for down in 0..side {
        // The same number of pixels left and right of it, growing to the whole side.
        let step = ((side - tip) / 2 * down + (side - 1) / 2) / (side - 1);
        row(left + (side - tip) / 2 - step, tip + 2 * step, down, color);
    }
    // A stroke and a dot, a gap between them, in the lower part where there is room.
    let thick = if side < 12 {
        2 - side % 2
    } else {
        2 + side % 2 + (side / 24) * 2
    };
    let at = left + (side - thick) / 2;
    let dot = thick.min(side / 6).max(1);
    let end = side - (side / 10).max(1);
    let stroke = side * 3 / 10;
    for down in stroke..end - dot - (side / 14).max(1) {
        row(at, thick, down, mark);
    }
    for down in end - dot..end {
        row(at, thick, down, mark);
    }
}

fn fill_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, paint: &Paint<'_>) {
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        pixmap.fill_rect(rect, paint, Transform::identity(), None);
    }
}

/// How much of the line the battery takes.
const BATTERY_SHARE: f32 = 0.95;

/// A battery filled to `percent`, in a square of whole pixels, with `sign` over it. A gap
/// around the sign is left clear, so that it stands out from the fill in any colours.
fn battery(
    pixmap: &mut Pixmap,
    (x, y, w, h): (i32, i32, i32, i32),
    percent: u8,
    color: Color,
    sign: Option<(Sign, Color)>,
) {
    let side = (w.min(h).max(0) as f32 * BATTERY_SHARE).round() as u32;
    let Some(mut square) = Pixmap::new(side, side) else {
        return;
    };
    let s = side as f32;
    let line = (s / 14.0).round().max(1.0);
    // Of the same parity as the square, so that it is in its middle.
    let even = |v: f32, of: f32| v.round() + (of - v.round()).rem_euclid(2.0);
    let body = even(s * 0.84, s);
    let nub = (s / 10.0).round().max(1.0);
    let left = (s - body) / 2.0;
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.r, color.g, color.b, color.a);
    paint.anti_alias = true;
    // Between the case and its filling.
    let space = (s / 30.0).round();
    let inset = line + space;
    let height = s - nub;
    let room = height - 2.0 * inset;
    let level = room * f32::from(percent.min(100)) / 100.0;
    fill_rect(
        &mut square,
        left + inset,
        s - inset - level,
        body - 2.0 * inset,
        level,
        &paint,
    );
    let sign = sign.and_then(|(kind, color)| Some((outline(kind, 0.0, s, nub, height)?, color)));
    let tip = even(body * 0.45, body);
    let case = [
        ((s - tip) / 2.0, 0.0, tip, nub),
        (left, nub, body, line),
        (left, s - line, body, line),
        (left, nub + line, line, height - 2.0 * line),
        (left + body - line, nub + line, line, height - 2.0 * line),
    ];
    finish(&mut square, &case, sign, s, paint);
    pixmap.draw_pixmap(
        x + (w - side as i32) / 2,
        y + (h - side as i32) / 2,
        square.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

/// As [`battery`], on its side: twice as wide as high, filled from the left.
fn lying(
    pixmap: &mut Pixmap,
    (x, y, w, h): (i32, i32, i32, i32),
    percent: u8,
    color: Color,
    sign: Option<(Sign, Color)>,
) {
    let high = h.min(w / 2).max(0);
    let wide = 2 * high;
    let Some(mut own) = Pixmap::new(wide as u32, high as u32) else {
        return;
    };
    let tall = high as f32;
    // The side of the square of an upright battery beside which lines and gaps weigh the same.
    let s = (tall * 1.25).round();
    let line = (s / 14.0).round().max(1.0);
    let space = (s / 30.0).round();
    let inset = line + space;
    let nub = (tall / 7.0).round().max(1.0);
    let body = wide as f32 - nub;
    // Of the same parity as what it is in the middle of.
    let even = |v: f32, of: f32| v.round() + (of - v.round()).rem_euclid(2.0);
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.r, color.g, color.b, color.a);
    paint.anti_alias = true;
    // To the nearest pixel, but neither empty nor full unless it is.
    let room = (body - 2.0 * inset).max(0.0);
    let percent = percent.min(100);
    let mut level = (room * f32::from(percent) / 100.0).round();
    if percent > 0 {
        level = level.max(1.0);
    }
    if percent < 100 {
        level = level.min(room - 1.0);
    }
    fill_rect(&mut own, inset, inset, level, tall - 2.0 * inset, &paint);
    let across = even(tall * 1.1, body);
    let start = (body - across) / 2.0;
    let sign =
        sign.and_then(|(kind, color)| Some((outline(kind, start, across, 0.0, tall)?, color)));
    let tip = even(tall * 0.45, tall);
    let case = [
        (body, (tall - tip) / 2.0, nub, tip),
        (0.0, 0.0, body, line),
        (0.0, tall - line, body, line),
        (0.0, line, line, tall - 2.0 * line),
        (body - line, line, line, tall - 2.0 * line),
    ];
    finish(&mut own, &case, sign, s, paint);
    pixmap.draw_pixmap(
        x + (w - wide) / 2,
        y + (h - high) / 2,
        own.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

/// What comes after the filling: a gap cleared around the sign, the case, and the sign.
fn finish(
    pixmap: &mut Pixmap,
    case: &[(f32, f32, f32, f32)],
    sign: Option<(Path, Color)>,
    side: f32,
    mut paint: Paint<'_>,
) {
    let clear = Paint {
        blend_mode: BlendMode::Clear,
        anti_alias: true,
        ..Paint::default()
    };
    if let Some((path, _)) = &sign {
        let gap = Stroke {
            width: 2.0 * (side / 24.0).round().max(1.0),
            ..Stroke::default()
        };
        pixmap.stroke_path(path, &clear, &gap, Transform::identity(), None);
    }
    for &(x, y, w, h) in case {
        fill_rect(pixmap, x, y, w, h, &paint);
    }
    if let Some((path, color)) = &sign {
        // What is under a translucent sign would show through it.
        pixmap.fill_path(path, &clear, FillRule::Winding, Transform::identity(), None);
        paint.set_color_rgba8(color.r, color.g, color.b, color.a);
        pixmap.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

/// The shapes to fill and the lines to stroke, on the grid.
fn shapes(symbol: Symbol) -> (Vec<Path>, Vec<Path>) {
    let mut filled = Vec::new();
    let mut stroked = Vec::new();
    let rect = |x, y, w, h| Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect);
    // Lines through points, closed or not.
    let line = |points: &[(f32, f32)], close: bool| {
        let mut path = PathBuilder::new();
        for (i, &(x, y)) in points.iter().enumerate() {
            if i == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y);
            }
        }
        if close {
            path.close();
        }
        path.finish()
    };
    match symbol {
        // Drawn by `battery`, in whole pixels.
        Symbol::Battery(_) | Symbol::Charging { .. } | Symbol::Plugged { .. } => {}
        // And by `lying`.
        Symbol::Lying { .. } | Symbol::Alert { .. } => {}
        Symbol::Speaker(_) | Symbol::Muted => {
            let cone = [
                (0.5, 5.5),
                (3.5, 5.5),
                (7.5, 1.5),
                (7.5, 14.5),
                (3.5, 10.5),
                (0.5, 10.5),
            ];
            filled.extend(line(&cone, true));
            if let Symbol::Speaker(waves) = symbol {
                for wave in 0..waves.min(3) {
                    // An arc of 90 degrees about the cone's mouth, as a quadratic curve.
                    let r = 2.5 + 2.6 * f32::from(wave);
                    let (dx, dy) = (r * 0.707, r * 0.707);
                    let mut path = PathBuilder::new();
                    path.move_to(7.5 + dx, 8.0 - dy);
                    path.quad_to(7.5 + r * 1.414, 8.0, 7.5 + dx, 8.0 + dy);
                    stroked.extend(path.finish());
                }
            } else {
                stroked.extend(line(&[(10.0, 5.5), (15.0, 10.5)], false));
                stroked.extend(line(&[(15.0, 5.5), (10.0, 10.5)], false));
            }
        }
        Symbol::Microphone(muted) => {
            let mut head = PathBuilder::new();
            head.move_to(6.0, 4.0);
            head.quad_to(6.0, 1.5, 8.0, 1.5);
            head.quad_to(10.0, 1.5, 10.0, 4.0);
            head.line_to(10.0, 7.5);
            head.quad_to(10.0, 10.0, 8.0, 10.0);
            head.quad_to(6.0, 10.0, 6.0, 7.5);
            head.close();
            filled.extend(head.finish());
            let mut holder = PathBuilder::new();
            holder.move_to(3.5, 7.5);
            holder.cubic_to(3.5, 13.75, 12.5, 13.75, 12.5, 7.5);
            stroked.extend(holder.finish());
            stroked.extend(line(&[(8.0, 12.25), (8.0, 14.75)], false));
            stroked.extend(line(&[(5.5, 15.0), (10.5, 15.0)], false));
            if muted {
                stroked.extend(line(&[(2.0, 2.0), (14.0, 14.0)], false));
            }
        }
        Symbol::Sun => {
            filled.extend(PathBuilder::from_circle(8.0, 8.0, 3.0));
            for (x, y) in [(1.0, 0.0), (0.707, 0.707), (0.0, 1.0), (-0.707, 0.707)] {
                for side in [1.0, -1.0] {
                    let at = |r: f32| (8.0 + side * r * x, 8.0 + side * r * y);
                    stroked.extend(line(&[at(5.0), at(7.5)], false));
                }
            }
        }
        Symbol::Cup(steaming) => {
            let cup = [
                (2.0, 7.0),
                (11.0, 7.0),
                (11.0, 12.0),
                (9.0, 14.5),
                (4.0, 14.5),
                (2.0, 12.0),
            ];
            if steaming {
                filled.extend(line(&cup, true));
                for x in [4.0, 6.5, 9.0] {
                    stroked.extend(line(&[(x, 5.0), (x + 1.0, 3.0), (x, 1.0)], false));
                }
            } else {
                stroked.extend(line(&cup, true));
            }
            stroked.extend(line(
                &[(11.0, 8.0), (14.0, 8.5), (13.5, 11.0), (11.0, 11.5)],
                false,
            ));
        }
        Symbol::Play => {
            filled.extend(line(&[(4.0, 2.0), (14.0, 8.0), (4.0, 14.0)], true));
        }
        Symbol::Pause => {
            filled.extend(rect(3.5, 2.5, 3.25, 11.0));
            filled.extend(rect(9.25, 2.5, 3.25, 11.0));
        }
        Symbol::Headphones => {
            let mut band = PathBuilder::new();
            // Ends above the pads: a translucent colour would show the overlap.
            band.move_to(2.75, 8.25);
            band.cubic_to(2.75, -0.25, 13.25, -0.25, 13.25, 8.25);
            stroked.extend(band.finish());
            filled.extend(rect(1.5, 9.0, 4.0, 6.0));
            filled.extend(rect(10.5, 9.0, 4.0, 6.0));
        }
    }
    (filled, stroked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(symbol: Symbol, side: i32) -> Vec<u8> {
        let mut pixmap = Pixmap::new(48, 48).expect("a size");
        draw(
            &mut pixmap,
            (0, 0, side, side),
            symbol,
            Color::rgb(0xffffff, 100),
        );
        pixmap.take()
    }

    const SIGN: Color = Color {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };

    fn charging(percent: u8) -> Symbol {
        Symbol::Charging {
            percent,
            sign: SIGN,
        }
    }

    fn plugged(percent: u8) -> Symbol {
        Symbol::Plugged {
            percent,
            sign: SIGN,
        }
    }

    fn covered(data: &[u8]) -> usize {
        data.chunks(4).filter(|p| p[3] > 0).count()
    }

    #[test]
    fn every_state_looks_different_also_at_the_bar_s_size() {
        use Symbol::*;
        let all = [
            Battery(0),
            Battery(50),
            Battery(100),
            charging(0),
            charging(50),
            charging(100),
            plugged(0),
            plugged(50),
            plugged(100),
            Speaker(1),
            Speaker(2),
            Speaker(3),
            Muted,
            Headphones,
            Sun,
            Cup(false),
            Cup(true),
            Play,
            Pause,
        ];
        let pictures: Vec<_> = all.iter().map(|&s| drawn(s, 16)).collect();
        for (i, a) in pictures.iter().enumerate() {
            assert!(covered(a) > 20, "{:?} is empty", all[i]);
            for (j, b) in pictures.iter().enumerate().skip(i + 1) {
                assert!(a != b, "{:?} and {:?} look alike", all[i], all[j]);
            }
        }
    }

    #[test]
    fn a_fuller_battery_covers_more() {
        let level = |p| covered(&drawn(Symbol::Battery(p), 32));
        assert!(level(10) < level(50) && level(50) < level(90));
    }

    #[test]
    fn a_sign_keeps_the_level_readable_beside_it() {
        // At the size of a bar 24 thick, of 100 % scale.
        for symbol in [charging as fn(u8) -> Symbol, plugged] {
            let levels: Vec<_> = [0, 25, 50, 75, 100].map(|p| drawn(symbol(p), 12)).into();
            for pair in levels.windows(2) {
                assert!(covered(&pair[0]) <= covered(&pair[1]));
                assert!(pair[0] != pair[1], "{:?} hides a step", symbol(0));
            }
            // The sign is there in its own colour, at both ends.
            for level in [&levels[0], &levels[4]] {
                let signs = level.chunks(4).filter(|p| p[0] > 128 && p[1] < 64).count();
                // A bolt in a square of 11 pixels has few that are not anti-aliased.
                assert!(signs >= 5, "{signs}");
            }
        }
    }

    #[test]
    fn the_upright_battery_keeps_its_pixels() {
        // All sizes of a line, in every state. A change of this number is a change of what
        // users see.
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for side in 1..=96 {
            for percent in [0, 5, 20, 50, 80, 100] {
                for symbol in [
                    Symbol::Battery(percent),
                    charging(percent),
                    plugged(percent),
                ] {
                    let mut pixmap = Pixmap::new(100, 100).expect("a size");
                    let color = Color::rgb(0x00ff00, 80);
                    draw(&mut pixmap, (1, 2, side + 7, side), symbol, color);
                    for byte in pixmap.data() {
                        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
                    }
                }
            }
        }
        assert_eq!(hash, 0x7f0f_ad67_c35c_0149, "{hash:#x}");
    }

    /// Which pixels of a battery on its side, drawn `high` pixels high, are covered.
    fn lain(symbol: Symbol, high: i32) -> Vec<Vec<bool>> {
        let mut pixmap = Pixmap::new(2 * high as u32, high as u32).expect("a size");
        let white = Color::rgb(0xffffff, 100);
        draw(&mut pixmap, (0, 0, 2 * high, high), symbol.lying(), white);
        let rows = pixmap.data().chunks(8 * high as usize);
        rows.map(|row| {
            row.chunks(4)
                .map(|p| {
                    assert!(p[3] == 0 || p[3] == 255, "{symbol:?} at {high}: {}", p[3]);
                    p[3] > 0
                })
                .collect()
        })
        .collect()
    }

    /// The columns of filling, on the row through the middle.
    fn filled(picture: &[Vec<bool>]) -> usize {
        let count = |p: &[Vec<bool>]| p[p.len() / 2].iter().filter(|&&p| p).count();
        count(picture) - count(&lain(Symbol::Battery(0), picture.len() as i32))
    }

    #[test]
    fn a_battery_on_its_side_is_on_whole_pixels_and_has_its_cap_on_the_right() {
        for high in 6..=96 {
            for percent in [0, 5, 20, 50, 80, 100] {
                let picture = lain(Symbol::Battery(percent), high);
                let h = high as usize;
                // The case begins in the first column and takes the whole height.
                assert!(picture.iter().all(|row| row[0]), "{high}");
                // The cap is in the last column, in the middle of the height.
                let cap: Vec<bool> = picture.iter().map(|row| row[2 * h - 1]).collect();
                let above = cap.iter().take_while(|&&p| !p).count();
                let below = cap.iter().rev().take_while(|&&p| !p).count();
                assert!(above == below && above > 0, "{high}: {above} {below}");
                // The same above and below the middle.
                assert!(picture.iter().eq(picture.iter().rev()), "{high} {percent}");
            }
        }
    }

    #[test]
    fn a_battery_on_its_side_fills_from_the_left_to_its_level() {
        // As high as on bars of 24 to 72 at scales 1 to 2.
        for high in [10, 13, 16, 17, 21, 32, 60] {
            let columns = [0, 5, 20, 50, 80, 100].map(|p| filled(&lain(Symbol::Battery(p), high)));
            assert_eq!(columns[0], 0, "{high}: {columns:?}");
            assert!(columns[1] >= 1, "{high}: {columns:?}");
            assert!(
                columns.windows(2).all(|w| w[0] < w[1]),
                "{high}: {columns:?}"
            );
            // Halfway and four fifths, to the pixel.
            let full = columns[5] as f32;
            assert!((columns[3] as f32 - full * 0.5).abs() <= 0.5, "{columns:?}");
            assert!((columns[4] as f32 - full * 0.8).abs() <= 0.5, "{columns:?}");
            // One less than full is not full.
            assert!(filled(&lain(Symbol::Battery(99), high)) < columns[5]);
        }
    }

    #[test]
    fn a_sign_on_a_battery_on_its_side_leaves_every_level_apart() {
        let color = Color::rgb(0x00ff00, 100);
        for (width, high) in [(20, 10), (32, 16), (64, 32)] {
            for symbol in [charging as fn(u8) -> Symbol, plugged] {
                let pictures = [5, 20, 50, 80, 100].map(|p| {
                    let mut pixmap = Pixmap::new(64, 32).expect("a size");
                    let at = (0, 0, width, high);
                    draw(&mut pixmap, at, symbol(p).lying(), color);
                    pixmap.take()
                });
                for pair in pictures.windows(2) {
                    assert!(pair[0] != pair[1], "{:?} hides a step", symbol(0));
                }
                for picture in &pictures {
                    let signs = picture.chunks(4).filter(|p| p[0] > 128 && p[1] < 64);
                    assert!(signs.count() >= 3);
                }
            }
        }
    }

    #[test]
    fn only_batteries_lie_down() {
        assert_eq!(Symbol::Sun.lying(), Symbol::Sun);
        let lying = |sign| Symbol::Lying { percent: 7, sign };
        assert_eq!(Symbol::Battery(7).lying(), lying(None));
        assert_eq!(charging(7).lying(), lying(Some((Sign::Bolt, SIGN))));
        assert_eq!(plugged(7).lying(), lying(Some((Sign::Plug, SIGN))));
    }

    #[test]
    fn a_battery_on_its_side_is_twice_as_wide_as_high_and_fits_its_room() {
        let any = (i32::MAX, i32::MAX);
        assert_eq!(lying_size(20, any), (30, 15));
        assert_eq!(lying_size(23, any), (34, 17));
        assert_eq!(lying_size(23, (21, i32::MAX)), (20, 10));
        assert_eq!(lying_size(23, (i32::MAX, 12)), (24, 12));
        assert_eq!(lying_size(23, (-3, i32::MAX)), (0, 0));
        assert_eq!(lying_size(0, any), (0, 0));
    }

    #[test]
    fn no_room_draws_nothing() {
        let lying = charging(50).lying();
        assert_eq!(covered(&drawn(lying, 0)), 0);
        assert_eq!(covered(&drawn(lying, 1)), 0);
        assert_eq!(covered(&drawn(charging(50), 0)), 0);
    }
}
