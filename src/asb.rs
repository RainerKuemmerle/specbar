//! tint2's `*_asb` colour adjustment: alpha, saturation and brightness, as `adjust_asb` in its
//! `common.c` computes them.

/// In percent: `alpha` scales opacity, the others are added.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Asb {
    pub alpha: u8,
    pub saturation: i8,
    pub brightness: i8,
}

impl Default for Asb {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Asb {
    pub const IDENTITY: Self = Self::new(100, 0, 0);

    pub const fn new(alpha: u8, saturation: i8, brightness: i8) -> Self {
        Self {
            alpha,
            saturation,
            brightness,
        }
    }

    /// Adjusts pixels of straight (not premultiplied) RGBA. Transparent ones stay as they are.
    pub fn apply(self, rgba: &mut [u8]) {
        if self == Self::IDENTITY {
            return;
        }
        let alpha = f32::from(self.alpha) / 100.0;
        let saturation = f32::from(self.saturation) / 100.0;
        let brightness = f32::from(self.brightness) / 100.0;
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let [r, g, b, a] = *pixel;
            if a == 0 {
                continue;
            }
            let mut rgb = [r, g, b];
            if self.saturation != 0 {
                rgb = saturate(rgb, saturation);
            }
            // Added in floating point and truncated, as C's `int += float` does.
            let rgb = rgb.map(|c| (f32::from(c) + brightness * 255.0).clamp(0.0, 255.0) as u8);
            let a = (f32::from(a) * alpha).clamp(0.0, 255.0) as u8;
            *pixel = [rgb[0], rgb[1], rgb[2], a];
        }
    }
}

/// Through HSV, with `by` added to the saturation.
fn saturate([r, g, b]: [u8; 3], by: f32) -> [u8; 3] {
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    let value = f32::from(max) / 255.0;
    let saturation = if max == 0 {
        0.0
    } else {
        f32::from(delta) / f32::from(max)
    };
    // In sixths of a turn.
    let hue = if delta == 0 {
        0.0
    } else {
        let part = |c: u8| f32::from(max - c) / f32::from(delta);
        let hue = if r == max {
            part(b) - part(g)
        } else if g == max {
            2.0 + part(r) - part(b)
        } else {
            4.0 + part(g) - part(r)
        };
        hue.rem_euclid(6.0)
    };
    let saturation = (saturation + by).clamp(0.0, 1.0);
    let f = hue.fract();
    let byte = |v: f32| (v * 255.0 + 0.5) as u8;
    let v = byte(value);
    let p = byte(value * (1.0 - saturation));
    let q = byte(value * (1.0 - saturation * f));
    let t = byte(value * (1.0 - saturation * (1.0 - f)));
    match hue as u8 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adjust(asb: Asb, mut pixel: [u8; 4]) -> [u8; 4] {
        asb.apply(&mut pixel);
        pixel
    }

    #[test]
    fn brightness_is_added_and_truncated_like_tint2() {
        // 25.5 and 63.75 are added, then cut off.
        let hover = Asb::new(100, 0, 10);
        assert_eq!(adjust(hover, [0, 100, 250, 200]), [25, 125, 255, 200]);
        let pressed = Asb::new(100, 0, 25);
        assert_eq!(adjust(pressed, [0, 100, 250, 200]), [63, 163, 255, 200]);
        assert_eq!(
            adjust(Asb::new(100, 0, -10), [20, 100, 30, 9]),
            [0, 74, 4, 9]
        );
    }

    #[test]
    fn alpha_is_scaled_and_truncated() {
        assert_eq!(adjust(Asb::new(35, 0, 0), [1, 2, 3, 255]), [1, 2, 3, 89]);
        assert_eq!(adjust(Asb::new(90, 0, 0), [1, 2, 3, 255]), [1, 2, 3, 229]);
    }

    #[test]
    fn saturation_keeps_hue_and_value() {
        assert_eq!(
            adjust(Asb::new(100, -100, 0), [200, 100, 50, 255]),
            [200, 200, 200, 255]
        );
        for pixel in [[200, 100, 50, 255], [50, 200, 100, 7], [100, 50, 200, 1]] {
            let full = adjust(Asb::new(100, 100, 0), pixel);
            assert_eq!(full.iter().take(3).max(), Some(&200));
            assert_eq!(full.iter().take(3).min(), Some(&0));
        }
        // grey has no hue to strengthen: as tint2, it turns towards red
        assert_eq!(
            adjust(Asb::new(100, 50, 0), [100, 100, 100, 255]),
            [100, 50, 50, 255]
        );
    }

    #[test]
    fn transparent_pixels_and_the_identity_change_nothing() {
        assert_eq!(adjust(Asb::new(50, 50, 50), [9, 9, 9, 0]), [9, 9, 9, 0]);
        assert_eq!(adjust(Asb::IDENTITY, [9, 8, 7, 6]), [9, 8, 7, 6]);
    }
}
