//! The battery, the speaker, the sun and the cup, drawn by the bar where no installed font has the glyph that the
//! configuration names.

use tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};

use crate::style::Color;

/// What is to be told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// Running on it, or full: filled to the percentage.
    Battery(u8),
    Charging,
    /// On mains, neither charging nor full.
    Plugged,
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
    // The case of a battery with its nub.
    let case = |filled: &mut Vec<Path>, stroked: &mut Vec<Path>| {
        filled.extend(rect(6.0, 0.5, 4.0, 2.0));
        stroked.extend(rect(3.75, 3.25, 8.5, 12.0));
    };
    match symbol {
        Symbol::Battery(percent) => {
            case(&mut filled, &mut stroked);
            let height = 9.5 * f32::from(percent.min(100)) / 100.0;
            filled.extend(rect(5.25, 14.0 - height, 5.5, height));
        }
        Symbol::Charging => {
            case(&mut filled, &mut stroked);
            let bolt = [
                (9.5, 4.5),
                (5.5, 10.0),
                (7.75, 10.0),
                (6.5, 14.0),
                (10.5, 8.5),
                (8.25, 8.5),
            ];
            filled.extend(line(&bolt, true));
        }
        Symbol::Plugged => {
            filled.extend(rect(5.0, 0.5, 1.75, 4.5));
            filled.extend(rect(9.25, 0.5, 1.75, 4.5));
            let body = [
                (3.0, 5.0),
                (13.0, 5.0),
                (13.0, 8.0),
                (10.0, 12.0),
                (6.0, 12.0),
                (3.0, 8.0),
            ];
            filled.extend(line(&body, true));
            filled.extend(rect(7.0, 12.0, 2.0, 3.5));
        }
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
            Charging,
            Plugged,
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
    fn no_room_draws_nothing() {
        assert_eq!(covered(&drawn(Symbol::Charging, 0)), 0);
    }
}
