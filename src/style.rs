//! Colours and backgrounds, modelled on tint2's numbered backgrounds.

/// A colour with straight (not premultiplied) alpha.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    /// `0xrrggbb` with an opacity in percent, as tint2 writes colours.
    pub const fn rgb(rgb: u32, opacity: u8) -> Self {
        Self {
            r: (rgb >> 16) as u8,
            g: (rgb >> 8) as u8,
            b: rgb as u8,
            a: ((opacity as u32 * 255 + 50) / 100) as u8,
        }
    }

    /// Parses `"#rrggbb"` with an optional opacity in percent, such as `"#181818 85"`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let invalid = || format!("invalid colour {text:?}: expected \"#rrggbb [opacity 0-100]\"");
        let mut words = text.split_ascii_whitespace();
        let hex = words
            .next()
            .and_then(|w| w.strip_prefix('#'))
            .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(invalid)?;
        let rgb = u32::from_str_radix(hex, 16).map_err(|_| invalid())?;
        let opacity = match words.next() {
            None => 100,
            Some(word) => word
                .parse()
                .ok()
                .filter(|o| *o <= 100)
                .ok_or_else(invalid)?,
        };
        if words.next().is_some() {
            return Err(invalid());
        }
        Ok(Self::rgb(rgb, opacity))
    }
}

/// How an item looks in one pointer state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Paint {
    pub fill: Color,
    pub border: Color,
}

/// The pointer state of an item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Normal,
    Hover,
    Pressed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Background {
    /// In logical pixels.
    pub border_width: u32,
    /// Of the corners, in logical pixels; 0 for square ones.
    pub radius: u32,
    pub normal: Paint,
    pub hover: Paint,
    pub pressed: Paint,
}

impl Background {
    /// Of a background that does not say.
    pub(crate) const BORDER_WIDTH: u32 = 1;

    /// The same paint in every state.
    pub const fn flat(fill: Color, border: Color) -> Self {
        let paint = Paint { fill, border };
        Self {
            border_width: Self::BORDER_WIDTH,
            radius: 0,
            normal: paint,
            hover: paint,
            pressed: paint,
        }
    }

    /// How far in from the sides of a box its content has to stay, border included, to be clear
    /// of the round corners. `short` is the shorter side of the content: a radius larger than the
    /// box makes a round end, whose curve reaches in no further than that box asks for.
    pub fn corner_room(&self, short: i32) -> i32 {
        let border = f64::from(self.border_width);
        let radius = f64::from(self.radius);
        if radius <= border {
            return 0;
        }
        // The diagonal of the corner reaches the inner curve.
        let diagonal = std::f64::consts::FRAC_1_SQRT_2;
        let full = radius - (radius - border) * diagonal;
        let round_end = f64::from(short.max(0)) * (std::f64::consts::SQRT_2 - 1.0) / 2.0 + border;
        full.min(round_end).ceil() as i32
    }

    /// The padding of a popup: that of its table, raised where the round corners of its
    /// background need more room than border and padding give. See [`Self::corner_room`].
    pub fn popup_padding(background: Option<Self>, padding: [u32; 2], short: i32) -> [i32; 2] {
        let room = background.map_or(0, |b| b.corner_room(short) - b.border_width as i32);
        padding.map(|p| (p as i32).max(room))
    }

    pub const fn paint(&self, state: State) -> Paint {
        match state {
            State::Normal => self.normal,
            State::Hover => self.hover,
            State::Pressed => self.pressed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_keeps_clear_of_round_corners() {
        let room = |radius, border_width, short| {
            let background = Background {
                radius,
                border_width,
                ..Background::default()
            };
            background.corner_room(short)
        };
        assert_eq!(room(0, 1, 100), 0);
        // no more than the border and the padding of a popup give anyway
        assert_eq!(room(8, 1, 100), 4);
        assert_eq!(room(30, 1, 200), 10);
        assert_eq!(room(8, 0, 100), 3);
        // a border wider than the radius is square inside
        assert_eq!(room(2, 3, 100), 0);
        // one line of text in a pill
        assert_eq!(room(100, 1, 16), 5);
    }

    #[test]
    fn colours_have_an_optional_opacity() {
        assert_eq!(Color::parse("#181818").unwrap(), Color::rgb(0x181818, 100));
        let parsed = Color::parse("#e7E7e7 80").unwrap();
        assert_eq!((parsed.r, parsed.a), (0xe7, 204));
        assert_eq!(Color::parse("#000000 0").unwrap().a, 0);
    }

    #[test]
    fn bad_colours_are_rejected() {
        for bad in [
            "",
            "181818",
            "#1818",
            "#18181818",
            "#gggggg",
            "#+18181",
            "#181818 101",
            "#181818 -1",
            "#181818 85 1",
            "#ééé",
        ] {
            assert!(Color::parse(bad).is_err(), "{bad:?}");
        }
    }
}
