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
    /// A media player that plays.
    Play,
    /// One that does not.
    Pause,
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
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sign {
    Bolt,
    Plug,
}

/// The outline of `sign` in a square of `side` pixels, whose battery ends at `bottom` and
/// begins at `top`.
fn outline(sign: Sign, side: f32, top: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    let middle = side / 2.0;
    let height = side - top;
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
            let left = (side - width) / 2.0;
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
                ((side - thin) / 2.0, cord, thin, end - cord),
            ] {
                path.push_rect(Rect::from_xywh(x, y, w, h)?);
            }
        }
    }
    path.finish()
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
    let sign = sign.and_then(|(kind, color)| Some((outline(kind, s, nub)?, color)));
    let clear = Paint {
        blend_mode: BlendMode::Clear,
        anti_alias: true,
        ..Paint::default()
    };
    if let Some((path, _)) = &sign {
        let gap = Stroke {
            width: 2.0 * (s / 24.0).round().max(1.0),
            ..Stroke::default()
        };
        square.stroke_path(path, &clear, &gap, Transform::identity(), None);
    }
    let tip = even(body * 0.45, body);
    for (x, y, w, h) in [
        ((s - tip) / 2.0, 0.0, tip, nub),
        (left, nub, body, line),
        (left, s - line, body, line),
        (left, nub + line, line, height - 2.0 * line),
        (left + body - line, nub + line, line, height - 2.0 * line),
    ] {
        fill_rect(&mut square, x, y, w, h, &paint);
    }
    if let Some((path, color)) = &sign {
        // What is under a translucent sign would show through it.
        square.fill_path(path, &clear, FillRule::Winding, Transform::identity(), None);
        paint.set_color_rgba8(color.r, color.g, color.b, color.a);
        square.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    pixmap.draw_pixmap(
        x + (w - side as i32) / 2,
        y + (h - side as i32) / 2,
        square.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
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
    fn no_room_draws_nothing() {
        assert_eq!(covered(&drawn(charging(50), 0)), 0);
    }
}
