//! Colours by name: the built-in themes, theme files and how a name becomes a colour. A theme is
//! a map from names to colours or to other names; nothing else, so that a theme file cannot run
//! anything. See `specs/019-themes/`; the roles are listed in `docs/configuration.md`.

use std::collections::BTreeMap;

use crate::style::Color;

/// The themes that are built in. The first is the default.
pub const BUILT_IN: [&str; 5] = [
    "default",
    "catppuccin-latte",
    "catppuccin-frappe",
    "catppuccin-macchiato",
    "catppuccin-mocha",
];

/// More names than this no theme needs.
pub const MAX_COLOURS: usize = 256;

/// A colour as a file writes it.
#[derive(Clone, Debug, PartialEq)]
pub enum ColorRef {
    Literal(Color),
    /// A name, with an opacity in percent that replaces that of the name's colour.
    Name(String, Option<u8>),
}

/// Whether `name` can name a colour.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

impl ColorRef {
    /// Parses `"#rrggbb [opacity]"` or `"name [opacity]"`.
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.trim_start().starts_with('#') {
            return Color::parse(text).map(Self::Literal);
        }
        let invalid =
            || format!("invalid colour {text:?}: expected \"#rrggbb [opacity 0-100]\" or a name");
        let mut words = text.split_ascii_whitespace();
        let name = words.next().filter(|n| valid_name(n)).ok_or_else(invalid)?;
        let opacity = words
            .next()
            .map(|word| word.parse().ok().filter(|o| *o <= 100).ok_or_else(invalid))
            .transpose()?;
        if words.next().is_some() {
            return Err(invalid());
        }
        Ok(Self::Name(name.to_owned(), opacity))
    }
}

/// `color` with the opacity `opacity`, if one is given.
fn faded(color: Color, opacity: Option<u8>) -> Color {
    match opacity {
        Some(o) => Color {
            a: Color::rgb(0, o).a,
            ..color
        },
        None => color,
    }
}

/// Names and what they stand for, before they are resolved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Theme {
    pub colours: BTreeMap<String, ColorRef>,
    /// Dark text on light surfaces.
    pub light: bool,
}

/// The names that could not be resolved, and why.
#[derive(Debug, PartialEq, Eq)]
pub struct Unresolved {
    /// The name whose entry is wrong.
    pub name: String,
    pub what: String,
}

/// Every name of a theme, resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    colours: BTreeMap<String, Color>,
    pub light: bool,
}

impl Palette {
    /// Resolves every name of `theme`, also those that nothing uses.
    pub fn new(theme: &Theme) -> Result<Self, Unresolved> {
        let mut colours = BTreeMap::new();
        for name in theme.colours.keys() {
            // Followed until a colour; a chain longer than the map goes in a circle.
            let (mut at, mut opacity) = (name, None);
            let mut steps = 0;
            let color = loop {
                let fail = |what: String| Unresolved {
                    name: at.clone(),
                    what,
                };
                match &theme.colours[at] {
                    ColorRef::Literal(color) => break *color,
                    ColorRef::Name(next, own) => {
                        opacity = opacity.or(*own);
                        steps += 1;
                        if steps > theme.colours.len() {
                            return Err(fail("the names refer to each other in a circle".into()));
                        }
                        at = theme
                            .colours
                            .get_key_value(next)
                            .ok_or_else(|| fail(format!("unknown colour {next:?}")))?
                            .0;
                    }
                }
            };
            colours.insert(name.clone(), faded(color, opacity));
        }
        Ok(Self {
            colours,
            light: theme.light,
        })
    }

    /// The colour that `reference` means, or why it means none.
    pub fn get(&self, reference: &ColorRef) -> Result<Color, String> {
        match reference {
            ColorRef::Literal(color) => Ok(*color),
            ColorRef::Name(name, opacity) => self
                .colours
                .get(name)
                .map(|color| faded(*color, *opacity))
                .ok_or_else(|| format!("unknown colour {name:?}")),
        }
    }

    /// The colour of a role, which every built-in theme has.
    pub fn role(&self, name: &str) -> Color {
        debug_assert!(self.colours.contains_key(name), "{name}");
        self.colours.get(name).copied().unwrap_or_default()
    }
}

impl Default for Palette {
    fn default() -> Self {
        // The default theme has no name that fails.
        Self::new(&built_in("default").unwrap_or_default()).unwrap_or_default()
    }
}

/// The look of the reference tint2 setup.
const DEFAULT: [(&str, &str); 20] = [
    ("text", "#e7e7e7 80"),
    ("subtext", "text 55"),
    ("muted", "text 40"),
    ("dimmed", "text 35"),
    ("surface", "#181818 85"),
    ("border", "#303030 85"),
    ("pressed", "#303030 85"),
    ("pressed-border", "#606060 85"),
    ("selected", "#404040 85"),
    ("selected-border", "#808080 85"),
    ("highlight", "#cfcfcf"),
    ("highlight-border", "#e7e7e7"),
    ("accent", "#cfcfcf"),
    ("active", "accent 50"),
    ("active-border", "highlight-border 50"),
    ("grid", "#808080 35"),
    ("good", "#008000"),
    ("warning", "#ffa500"),
    ("critical", "#ff0000"),
    ("weekend", "#e78284"),
];

/// The roles of the dark Catppuccin flavours, in their own colour names. Surfaces are nearly
/// opaque: the research of the themes has the contrast.
const DARK: [(&str, &str); 19] = [
    ("subtext", "subtext0"),
    ("muted", "subtext0"),
    ("dimmed", "overlay1"),
    ("surface", "base 95"),
    ("border", "surface1 95"),
    ("pressed", "surface0 95"),
    ("pressed-border", "surface2 95"),
    ("selected", "surface0 95"),
    ("selected-border", "accent 85"),
    ("highlight", "overlay2"),
    ("highlight-border", "overlay2"),
    ("active", "accent 20"),
    ("active-border", "accent"),
    ("grid", "overlay0 50"),
    ("good", "green"),
    ("warning", "yellow"),
    ("critical", "red"),
    ("weekend", "red"),
    ("accent", "mauve"),
];

/// What the light flavour does differently.
const LATTE: [(&str, &str); 7] = [
    ("subtext", "subtext1"),
    ("pressed", "surface1 95"),
    ("selected", "crust 95"),
    ("highlight", "overlay0"),
    ("highlight-border", "overlay0"),
    // Latte's own are too faint on a light bar: mixed with black.
    ("good", "#338022"),
    ("warning", "#9c6314"),
];

/// Catppuccin's palette, version 1.8.0, <https://github.com/catppuccin/palette>, under the MIT
/// licence in `LICENSE.catppuccin`. Latte, Frappé, Macchiato, Mocha.
const CATPPUCCIN: [(&str, [u32; 4]); 26] = [
    ("rosewater", [0xdc8a78, 0xf2d5cf, 0xf4dbd6, 0xf5e0dc]),
    ("flamingo", [0xdd7878, 0xeebebe, 0xf0c6c6, 0xf2cdcd]),
    ("pink", [0xea76cb, 0xf4b8e4, 0xf5bde6, 0xf5c2e7]),
    ("mauve", [0x8839ef, 0xca9ee6, 0xc6a0f6, 0xcba6f7]),
    ("red", [0xd20f39, 0xe78284, 0xed8796, 0xf38ba8]),
    ("maroon", [0xe64553, 0xea999c, 0xee99a0, 0xeba0ac]),
    ("peach", [0xfe640b, 0xef9f76, 0xf5a97f, 0xfab387]),
    ("yellow", [0xdf8e1d, 0xe5c890, 0xeed49f, 0xf9e2af]),
    ("green", [0x40a02b, 0xa6d189, 0xa6da95, 0xa6e3a1]),
    ("teal", [0x179299, 0x81c8be, 0x8bd5ca, 0x94e2d5]),
    ("sky", [0x04a5e5, 0x99d1db, 0x91d7e3, 0x89dceb]),
    ("sapphire", [0x209fb5, 0x85c1dc, 0x7dc4e4, 0x74c7ec]),
    ("blue", [0x1e66f5, 0x8caaee, 0x8aadf4, 0x89b4fa]),
    ("lavender", [0x7287fd, 0xbabbf1, 0xb7bdf8, 0xb4befe]),
    ("text", [0x4c4f69, 0xc6d0f5, 0xcad3f5, 0xcdd6f4]),
    ("subtext1", [0x5c5f77, 0xb5bfe2, 0xb8c0e0, 0xbac2de]),
    ("subtext0", [0x6c6f85, 0xa5adce, 0xa5adcb, 0xa6adc8]),
    ("overlay2", [0x7c7f93, 0x949cbb, 0x939ab7, 0x9399b2]),
    ("overlay1", [0x8c8fa1, 0x838ba7, 0x8087a2, 0x7f849c]),
    ("overlay0", [0x9ca0b0, 0x737994, 0x6e738d, 0x6c7086]),
    ("surface2", [0xacb0be, 0x626880, 0x5b6078, 0x585b70]),
    ("surface1", [0xbcc0cc, 0x51576d, 0x494d64, 0x45475a]),
    ("surface0", [0xccd0da, 0x414559, 0x363a4f, 0x313244]),
    ("base", [0xeff1f5, 0x303446, 0x24273a, 0x1e1e2e]),
    ("mantle", [0xe6e9ef, 0x292c3c, 0x1e2030, 0x181825]),
    ("crust", [0xdce0e8, 0x232634, 0x181926, 0x11111b]),
];

/// The built-in theme of this name.
pub fn built_in(name: &str) -> Option<Theme> {
    let index = BUILT_IN.iter().position(|b| *b == name)?;
    let mut theme = Theme::default();
    let mut add = |entries: &[(&str, &str)]| {
        for (name, value) in entries {
            // Every entry is one; a test resolves them all.
            if let Ok(value) = ColorRef::parse(value) {
                theme.colours.insert((*name).to_owned(), value);
            }
        }
    };
    if index == 0 {
        add(&DEFAULT);
        return Some(theme);
    }
    let flavour = index - 1;
    add(&DARK);
    if flavour == 0 {
        add(&LATTE);
        theme.light = true;
    }
    for (name, values) in CATPPUCCIN {
        let color = Color::rgb(values[flavour], 100);
        theme
            .colours
            .insert(name.to_owned(), ColorRef::Literal(color));
    }
    Some(theme)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(entries: &[(&str, &str)]) -> Theme {
        let colours = entries
            .iter()
            .map(|(n, v)| ((*n).to_owned(), ColorRef::parse(v).unwrap()))
            .collect();
        Theme {
            colours,
            light: false,
        }
    }

    #[test]
    fn references_are_a_colour_or_a_name_with_an_opacity() {
        let name = |n: &str, o| ColorRef::Name(n.into(), o);
        assert_eq!(ColorRef::parse("text").unwrap(), name("text", None));
        assert_eq!(
            ColorRef::parse("surface0 8").unwrap(),
            name("surface0", Some(8))
        );
        assert!(matches!(
            ColorRef::parse("#000000 3"),
            Ok(ColorRef::Literal(_))
        ));
        for bad in ["", "Text", "a b", "a 101", "a 1 2", "a/b", "#12", "é"] {
            assert!(ColorRef::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn names_are_followed_and_the_outermost_opacity_wins() {
        let palette =
            Palette::new(&theme(&[("a", "b 50"), ("b", "c 10"), ("c", "#102030 80")])).unwrap();
        assert_eq!(palette.role("a"), Color::rgb(0x102030, 50));
        assert_eq!(palette.role("b"), Color::rgb(0x102030, 10));
        let get = |text: &str| palette.get(&ColorRef::parse(text).unwrap());
        assert_eq!(get("a 7").unwrap(), Color::rgb(0x102030, 7));
        assert_eq!(get("c").unwrap(), Color::rgb(0x102030, 80));
        assert!(get("d").unwrap_err().contains("\"d\""));
    }

    #[test]
    fn circles_and_unknown_names_are_named() {
        for circle in [&[("a", "a")][..], &[("a", "b"), ("b", "a")][..]] {
            let error = Palette::new(&theme(circle)).unwrap_err();
            assert!(error.what.contains("circle"), "{error:?}");
        }
        let error = Palette::new(&theme(&[("a", "b"), ("b", "no")])).unwrap_err();
        assert_eq!(error.name, "b");
        assert!(error.what.contains("\"no\""));
    }

    /// Every resolved colour of the first five themes, as they were when they were Rust tables.
    const GOLDEN: &str = include_str!("../tests/data/theme-colours.txt");

    #[test]
    fn the_first_five_themes_have_the_colours_they_had() {
        let mut table = String::new();
        for name in [
            "default",
            "catppuccin-frappe",
            "catppuccin-latte",
            "catppuccin-macchiato",
            "catppuccin-mocha",
        ] {
            let palette = Palette::new(&built_in(name).unwrap()).unwrap();
            table += &format!("{name} light {}\n", palette.light);
            for (colour, c) in &palette.colours {
                let [r, g, b, a] = [c.r, c.g, c.b, c.a];
                table += &format!("{name} {colour} #{r:02x}{g:02x}{b:02x}{a:02x}\n");
            }
        }
        if let Some(path) = std::env::var_os("GOLDEN_WRITE") {
            std::fs::write(path, &table).unwrap();
        }
        for (got, expected) in table.lines().zip(GOLDEN.lines()) {
            assert_eq!(got, expected);
        }
        assert_eq!(table, GOLDEN);
    }

    #[test]
    fn every_built_in_theme_resolves_and_has_every_role() {
        let roles: Vec<&str> = DEFAULT.iter().map(|r| r.0).collect();
        for name in BUILT_IN {
            let theme = built_in(name).unwrap();
            let palette = Palette::new(&theme).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            for role in &roles {
                assert!(palette.colours.contains_key(*role), "{name}: {role}");
            }
        }
        assert!(built_in("frappe").is_none());
    }

    /// `over` drawn on `under`, which is opaque.
    fn on(over: Color, under: [f64; 3]) -> [f64; 3] {
        let a = f64::from(over.a) / 255.0;
        let top = [over.r, over.g, over.b].map(f64::from);
        std::array::from_fn(|i| top[i] * a + under[i] * (1.0 - a))
    }

    /// The contrast ratio of WCAG.
    fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
        let luminance = |c: [f64; 3]| {
            let [r, g, b] = c.map(|v| {
                let v = v / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_is_readable_in_every_flavour_with_every_accent() {
        let accents: Vec<&str> = CATPPUCCIN.iter().take(14).map(|c| c.0).collect();
        for name in &BUILT_IN[1..] {
            for accent in &accents {
                let mut theme = built_in(name).unwrap();
                let reference = ColorRef::parse(accent).unwrap();
                theme.colours.insert("accent".into(), reference);
                let palette = Palette::new(&theme).unwrap();
                let role = |r: &str| palette.role(r);
                let need = |what: &str, color: Color, under: [f64; 3], least: f64| {
                    let got = contrast(on(color, under), under);
                    assert!(got >= least, "{name} {accent}: {what}: {got:.2} < {least}");
                };
                // The bar is transparent and popups lie over windows: black and white are the
                // worst that can be behind.
                for behind in [[0.0; 3], [255.0; 3]] {
                    let surface = on(role("surface"), behind);
                    let selected = on(role("selected"), behind);
                    for under in [surface, selected] {
                        need("text", role("text"), under, 4.5);
                        for r in ["subtext", "muted", "good", "warning", "critical", "weekend"] {
                            need(r, role(r), under, 3.0);
                        }
                        need("dimmed", role("dimmed"), under, 2.0);
                        // Today and the focused window.
                        need(
                            "text on active",
                            role("text"),
                            on(role("active"), under),
                            3.0,
                        );
                        // Under the pointer, as the item's background has it.
                        let hover = faded(role("highlight"), Some(30));
                        need("text on hover", role("text"), on(hover, under), 3.0);
                    }
                }
            }
        }
    }
}
