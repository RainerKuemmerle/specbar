//! Colours by name: the built-in themes, theme files and how a name becomes a colour. A theme is
//! a map from names to colours or to other names, and whether it is light; nothing else, so that
//! a theme file cannot run anything. The built-in themes are the files of `themes/`, in the same
//! format. See `specs/019-themes/` and `specs/034-themes-as-files/`; the roles are listed in
//! `docs/configuration.md`.

use std::collections::BTreeMap;
use std::ops::Range;

use serde::Deserialize;
use toml::Spanned;

use crate::style::Color;

// `BUILT_IN`: the name and the text of each file of `themes/`, the default first.
include!(concat!(env!("OUT_DIR"), "/themes.rs"));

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

    /// Every name, for what to say of one that there is not.
    pub fn names(&self) -> impl Iterator<Item = &str> + Clone {
        self.colours.keys().map(String::as_str)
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
        Self::new(&built_in(DEFAULT).unwrap_or_default()).unwrap_or_default()
    }
}

/// A theme file, a user's or one of `themes/`.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct File {
    /// A built-in theme to start from.
    base: Option<Spanned<String>>,
    light: Option<bool>,
    accent: Option<Spanned<ColorRef>>,
    palette: BTreeMap<String, Spanned<ColorRef>>,
}

/// Where each entry of a file is: its position, and its key up to its name.
pub type Places = BTreeMap<String, (Range<usize>, &'static str)>;

/// What is wrong with an entry: where in the text, its key, and what.
#[derive(Debug)]
pub struct Fault {
    /// Where the value is; `None` for the file as a whole.
    pub at: Option<Range<usize>>,
    pub key: String,
    pub what: String,
}

/// Puts the entries of a `[palette]` and an `accent` into `theme`, and returns where each is.
/// An entry with a mistake is left out and told in `faults`.
pub fn extend(
    theme: &mut Theme,
    accent: Option<Spanned<ColorRef>>,
    palette: BTreeMap<String, Spanned<ColorRef>>,
    faults: &mut Vec<Fault>,
) -> Places {
    let mut at = BTreeMap::new();
    let mut entries = BTreeMap::new();
    // The palette after the accent, so that it wins.
    let accent = accent.map(|a| ("accent".to_owned(), a, "accent"));
    let palette = palette.into_iter().map(|(n, v)| (n, v, "palette."));
    for (name, value, key) in accent.into_iter().chain(palette) {
        let span = value.span();
        if !valid_name(&name) {
            faults.push(Fault {
                at: Some(span),
                key: format!("palette.{name}"),
                what: "a name is a-z, digits, \"-\" and \"_\"".to_owned(),
            });
            continue;
        }
        entries.insert(name.clone(), value.into_inner());
        at.insert(name, (span, key));
    }
    let new = entries.keys().filter(|n| !theme.colours.contains_key(*n));
    if theme.colours.len() + new.count() > MAX_COLOURS {
        faults.push(Fault {
            at: None,
            key: "palette".to_owned(),
            what: format!("more than {MAX_COLOURS} names"),
        });
        return Places::new();
    }
    theme.colours.extend(entries);
    at
}

/// The theme that the values of a theme file describe, over the theme that `base` gives: the one
/// that the file names, or else the one for a file that names none.
pub fn from_parts(
    file: File,
    base: impl FnOnce(Option<&str>) -> Option<Theme>,
    faults: &mut Vec<Fault>,
) -> Option<(Theme, Places)> {
    let named = file.base.as_ref();
    let mut theme = match base(named.map(|b| b.get_ref().as_str())) {
        Some(theme) => theme,
        None => {
            faults.push(Fault {
                at: named.map(Spanned::span),
                key: "base".to_owned(),
                what: format!("no built-in theme {:?}", named.map_or("", |b| b.get_ref())),
            });
            return None;
        }
    };
    theme.light = file.light.unwrap_or(theme.light);
    let at = extend(&mut theme, file.accent, file.palette, faults);
    Some((theme, at))
}

/// The palette of `theme`, and every name of it that cannot be resolved, each given a colour of
/// its own so that the rest can be.
pub fn resolve(theme: &mut Theme) -> (Palette, Vec<Unresolved>) {
    let mut wrong = Vec::new();
    loop {
        match Palette::new(theme) {
            Ok(palette) => return (palette, wrong),
            Err(e) => {
                let black = ColorRef::Literal(Color::rgb(0, 100));
                theme.colours.insert(e.name.clone(), black);
                wrong.push(e);
            }
        }
    }
}

/// Whether a theme of this name is built in.
pub fn is_built_in(name: &str) -> bool {
    BUILT_IN.iter().any(|(built_in, _)| *built_in == name)
}

/// The built-in theme of a configuration that names none, and the base of a theme file without one.
pub(crate) const DEFAULT: &str = "default";

/// The built-in theme of this name.
pub fn built_in(name: &str) -> Option<Theme> {
    layered(BUILT_IN, name, BUILT_IN.len())
}

/// The theme `name` of `files`, over its bases, of which there are fewer than `depth`: more go
/// in a circle. A file without one starts from `default`, which starts from nothing.
fn layered(files: &[(&str, &str)], name: &str, depth: usize) -> Option<Theme> {
    let text = files.iter().find(|(n, _)| *n == name)?.1;
    let depth = depth.checked_sub(1)?;
    let file = toml::from_str(text).ok()?;
    let mut faults = Vec::new();
    let base = |base: Option<&str>| match base {
        None if name == DEFAULT => Some(Theme::default()),
        base => layered(files, base.unwrap_or(DEFAULT), depth),
    };
    let (theme, _) = from_parts(file, base, &mut faults)?;
    faults.is_empty().then_some(theme)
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

    /// The themes that are built in, all of them.
    fn names() -> impl Iterator<Item = &'static str> {
        BUILT_IN.iter().map(|t| t.0)
    }

    #[test]
    fn every_built_in_theme_resolves_and_has_every_role() {
        let default = built_in("default").unwrap();
        for name in names() {
            // Fails also for a file that is wrong and for bases that are unknown or in a circle.
            let theme = built_in(name).unwrap_or_else(|| panic!("themes/{name}.toml"));
            let palette = Palette::new(&theme).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            for role in default.colours.keys() {
                assert!(palette.colours.contains_key(role), "{name}: {role}");
            }
        }
        assert!(built_in("frappe").is_none());
    }

    #[test]
    fn the_default_is_listed_first_and_the_others_by_name() {
        let names: Vec<&str> = names().collect();
        assert_eq!(names[0], "default");
        assert!(names[1..].is_sorted(), "{names:?}");
        for name in names {
            // Whoever copies a file can call the copy the same.
            assert!(
                name.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
                "{name}"
            );
        }
    }

    #[test]
    fn bases_are_followed_but_not_in_a_circle() {
        let files = [
            ("default", "[palette]\na = \"#000001\"\nb = \"#000002\""),
            ("one", "light = true\n[palette]\nb = \"#000003\""),
            ("two", "base = \"one\""),
            ("three", "base = \"two\"\nlight = false"),
            ("self", "base = \"self\""),
            ("there", "base = \"back\""),
            ("back", "base = \"there\""),
            ("lost", "base = \"nowhere\""),
        ];
        let get = |name| layered(&files, name, files.len());
        let two = get("two").unwrap();
        assert!(two.light);
        assert_eq!(two.colours, get("one").unwrap().colours);
        assert_eq!(two.colours.len(), 2);
        assert!(!get("three").unwrap().light);
        for wrong in ["self", "there", "back", "lost"] {
            assert!(get(wrong).is_none(), "{wrong}");
        }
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

    /// Catppuccin's names that a user may give as `accent`.
    const ACCENTS: [&str; 14] = [
        "rosewater",
        "flamingo",
        "pink",
        "mauve",
        "red",
        "maroon",
        "peach",
        "yellow",
        "green",
        "teal",
        "sky",
        "sapphire",
        "blue",
        "lavender",
    ];

    #[test]
    fn text_is_readable_in_every_theme_with_every_accent() {
        // The default theme is tint2's look, which was not chosen for contrast.
        for name in names().filter(|name| *name != "default") {
            let own = built_in(name).unwrap();
            // Its own accent, and each of Catppuccin's that it has.
            let accents = ACCENTS.iter().filter(|a| own.colours.contains_key(**a));
            let accents: Vec<&str> = ["accent"].iter().chain(accents).copied().collect();
            if name.starts_with("catppuccin-") {
                assert_eq!(accents.len(), 1 + ACCENTS.len(), "{name}");
            }
            for accent in accents {
                let mut theme = own.clone();
                if accent != "accent" {
                    let reference = ColorRef::parse(accent).unwrap();
                    theme.colours.insert("accent".into(), reference);
                }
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
