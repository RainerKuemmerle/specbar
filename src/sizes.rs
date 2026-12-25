//! The sizes that follow the bar: the one rule, for lengths and font sizes that the
//! configuration does not set. The defaults are those of a bar 42 thick; another thickness
//! multiplies them by `size / 42`. See `specs/029-sizes-follow-bar/`.

use crate::config::Font;

/// The thickness that the built-in sizes are for.
pub const REFERENCE: u32 = 42;
/// The smallest points that text is scaled down to: a vertical bar is narrow, a horizontal one
/// has the height for more.
const MIN_POINTS: [f32; 2] = [6.0, 7.5];
/// What [`fit`] goes down to where nothing else makes a line fit.
const LAST_POINTS: f32 = 5.0;
/// As the largest that the configuration accepts.
const MAX_POINTS: f32 = 200.0;

/// Of one bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sizes {
    /// Its thickness.
    pub size: u32,
    pub horizontal: bool,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            size: REFERENCE,
            horizontal: false,
        }
    }
}

impl Sizes {
    /// A length of `at_reference` in the bar of 42, to whole pixels. What is there stays there.
    pub fn length(&self, at_reference: u32) -> u32 {
        let size = u64::from(self.size);
        let reference = u64::from(REFERENCE);
        let product = (u64::from(at_reference) * size).saturating_mul(2);
        let scaled = product.saturating_add(reference) / (2 * reference);
        u32::try_from(scaled)
            .unwrap_or(u32::MAX)
            .max(at_reference.min(1))
    }

    /// An icon or a task: no larger than the configuration accepts.
    pub fn icon(&self, at_reference: u32) -> u32 {
        self.length(at_reference).min(256)
    }

    /// A font of `at_reference` points in the bar of 42, to half points.
    pub fn points(&self, at_reference: f32) -> f32 {
        let scaled = at_reference * (self.size as f32 / REFERENCE as f32);
        let half = (scaled * 2.0).round() / 2.0;
        let least = at_reference.min(MIN_POINTS[usize::from(self.horizontal)]);
        half.clamp(least, MAX_POINTS)
    }
}

/// The lines, each with its font, that show `text` in `room` pixels across a vertical bar: as it
/// is if it fits, else smaller, else broken at its spaces. `width` measures a line in a font.
pub fn fit(
    text: &str,
    font: &Font,
    room: i32,
    mut width: impl FnMut(&str, &Font) -> i32,
) -> Vec<(String, Font)> {
    let sized = |size| Font {
        family: font.family.clone(),
        size,
    };
    // The largest size, in half points down to `least`, at which all `words` fit.
    let mut largest = |words: &[&str], least: f32| {
        let mut size = font.size;
        loop {
            let tried = sized(size);
            if words.iter().all(|w| width(w, &tried) <= room) {
                return Some(tried);
            }
            if size <= least {
                return None;
            }
            size = (size - 0.5).max(least);
        }
    };
    let words: Vec<&str> = text.split_whitespace().collect();
    let lines = |words: &[&str], font: &Font| {
        words
            .iter()
            .map(|w| ((*w).to_owned(), font.clone()))
            .collect()
    };
    if let Some(font) = largest(&[text], font.size.min(MIN_POINTS[0])) {
        return lines(&[text], &font);
    }
    let last = font.size.min(LAST_POINTS);
    if words.len() > 1 {
        let font = largest(&words, last).unwrap_or_else(|| sized(last));
        return lines(&words, &font);
    }
    let font = largest(&[text], last).unwrap_or_else(|| sized(last));
    lines(&[text], &font)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(size: u32) -> Sizes {
        Sizes {
            size,
            horizontal: false,
        }
    }

    #[test]
    fn nothing_changes_at_42() {
        for horizontal in [false, true] {
            let sizes = Sizes {
                size: 42,
                horizontal,
            };
            for n in 0..=1000 {
                assert_eq!(sizes.length(n), n);
            }
            for points in [1.0, 5.0, 6.0, 7.3, 8.0, 9.0, 10.0, 15.0, 20.0, 200.0] {
                if (points * 2.0_f32).fract() == 0.0 {
                    assert_eq!(sizes.points(points), points);
                }
            }
        }
    }

    #[test]
    fn lengths_are_proportional_whole_and_do_not_vanish() {
        assert_eq!(at(84).length(24), 48);
        assert_eq!(at(24).length(24), 14);
        assert_eq!(at(72).length(5), 9);
        assert_eq!(at(1).length(1), 1);
        assert_eq!(at(1).length(0), 0);
        assert_eq!(at(1000).icon(24), 256);
        assert_eq!(at(u32::MAX).length(u32::MAX), u32::MAX);
    }

    #[test]
    fn text_stays_readable() {
        assert_eq!(at(84).points(9.0), 18.0);
        assert_eq!(at(56).points(8.0), 10.5);
        assert_eq!(at(24).points(8.0), 6.0);
        assert_eq!(at(24).points(20.0), 11.5);
        let flat = Sizes {
            size: 24,
            horizontal: true,
        };
        assert_eq!(flat.points(9.0), 7.5);
        // A default below the floor is not raised to it.
        assert_eq!(flat.points(5.0), 5.0);
        assert_eq!(at(1000).points(20.0), 200.0);
    }

    /// Half a point of width for each character and point of size.
    fn fitted(text: &str, size: f32, room: i32) -> Vec<(String, f32)> {
        let font = Font {
            family: "monospace".into(),
            size,
        };
        let width = |t: &str, f: &Font| (t.chars().count() as f32 * f.size * 0.8).ceil() as i32;
        fit(text, &font, room, width)
            .into_iter()
            .map(|(t, f)| (t, f.size))
            .collect()
    }

    #[test]
    fn a_line_shrinks_then_breaks_then_shrinks_further() {
        let one = |t: &str, s| vec![(t.to_owned(), s)];
        assert_eq!(fitted("26 Dec", 8.0, 39), one("26 Dec", 8.0));
        assert_eq!(fitted("26 Dec", 8.0, 34), one("26 Dec", 7.0));
        assert_eq!(
            fitted("26 Dec", 8.0, 20),
            [("26".to_owned(), 8.0), ("Dec".to_owned(), 8.0)]
        );
        assert_eq!(fitted("13:45", 6.0, 21), one("13:45", 5.0));
        // Cut where nothing helps.
        assert_eq!(fitted("13:45", 6.0, 3), one("13:45", 5.0));
        assert_eq!(fitted("", 6.0, 0), one("", 6.0));
    }
}
