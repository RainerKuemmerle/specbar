//! `theme`, `accent` and `[palette]`, and the theme files.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use toml::Spanned;

use super::{Invalid, invalid_at, read};
use crate::config::Config;
use crate::theme::{self, ColorRef, Fault, Palette, Places, Theme};

/// A theme file has no use for more.
const MAX_THEME: u64 = 64 << 10;

/// Where the theme files of the configuration file at `path` are.
pub(super) fn themes_beside(path: &Path) -> PathBuf {
    path.parent().unwrap_or(Path::new("")).join("themes")
}

/// Whether a theme may be called this: it becomes the name of a file.
fn theme_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The message for what is wrong with `text`, which has the `[palette]` or is a theme file.
fn theme_fault(text: &str, fault: Fault) -> Invalid {
    match fault {
        Fault::Form(e) => Invalid(e.to_string()),
        Fault::At(at, what) => invalid_at(text, at, what),
    }
}

/// The theme of the file `path`, and where its entries are.
fn theme_from(path: &Path) -> Result<(Theme, String, Places), Invalid> {
    let in_file = |e: &dyn fmt::Display| Invalid(format!("theme {}: {e}", path.display()));
    let data = crate::file::read(path, MAX_THEME).map_err(|e| in_file(&e))?;
    let text = String::from_utf8(data).map_err(|e| in_file(&e))?;
    let base = |name: Option<&str>| theme::built_in(name.unwrap_or(theme::DEFAULT));
    let (theme, at) = theme::from_file(&text, base).map_err(|e| in_file(&theme_fault(&text, e)))?;
    Ok((theme, text, at))
}

/// The colours that `theme`, `accent` and `[palette]` of a configuration ask for.
pub(super) fn palette(
    text: &str,
    themes: Option<&Path>,
    name: Option<Spanned<String>>,
    accent: Option<Spanned<ColorRef>>,
    own: BTreeMap<String, Spanned<ColorRef>>,
) -> Result<Palette, Invalid> {
    // The file of the theme, its text and where its entries are.
    let mut file = None;
    let mut theme = match &name {
        None => theme::built_in(theme::DEFAULT).unwrap_or_default(),
        Some(name) => {
            let wanted = name.get_ref();
            match theme::built_in(wanted) {
                Some(theme) => theme,
                None => {
                    let unknown = |why: String| {
                        let what = format!("theme: unknown theme {wanted:?}{why}");
                        invalid_at(text, name.span().start, what)
                    };
                    if !theme_name(wanted) {
                        return Err(unknown(String::new()));
                    }
                    let path = themes.map(|dir| dir.join(format!("{wanted}.toml")));
                    let Some(path) = path.filter(|p| p.exists()) else {
                        let names: Vec<&str> = theme::BUILT_IN.iter().map(|t| t.0).collect();
                        let built_in = names.join(", ");
                        let why = format!(": built in are {built_in}; or themes/{wanted}.toml");
                        return Err(unknown(why));
                    };
                    let (theme, own_text, at) = theme_from(&path)?;
                    file = Some((path, own_text, at));
                    theme
                }
            }
        }
    };
    let at = theme::extend(&mut theme, accent, own).map_err(|e| theme_fault(text, e))?;
    Palette::new(&theme).map_err(|e| {
        let key = |prefix: &str| match prefix {
            "accent" => "accent".to_owned(),
            _ => format!("palette.{}", e.name),
        };
        if let Some((start, prefix)) = at.get(&e.name) {
            return invalid_at(text, *start, format!("{}: {}", key(prefix), e.what));
        }
        match &file {
            Some((path, own_text, at)) => {
                let (start, prefix) = at.get(&e.name).copied().unwrap_or((0, "palette."));
                let found = invalid_at(own_text, start, format!("{}: {}", key(prefix), e.what));
                Invalid(format!("theme {}: {found}", path.display()))
            }
            None => Invalid(format!("palette.{}: {}", e.name, e.what)),
        }
    })
}

impl Config {
    /// The theme file that the configuration file at `path` names, also if it is not there or
    /// the rest of either is wrong: what else to watch.
    pub fn theme_file(path: &Path) -> Option<PathBuf> {
        #[derive(Deserialize)]
        struct Named {
            theme: Option<String>,
        }
        let name = toml::from_str::<Named>(&read(path).ok()?).ok()?.theme?;
        (!theme::is_built_in(&name) && theme_name(&name))
            .then(|| themes_beside(path).join(format!("{name}.toml")))
    }
}

#[cfg(test)]
mod tests {
    use crate::asb::Asb;
    use crate::config::error;
    use crate::config::{ButtonFace, Config, Invalid};
    use crate::style::Color;
    use crate::theme;
    use std::path::PathBuf;

    #[test]
    fn names_work_wherever_colours_do() {
        let config = Config::parse(
            "[palette]\nmine = \"#010203 50\"\n\
             [clock]\ncolor = \"mine\"\n\
             [background.box]\nfill = \"mine 20\"\nhover = { border = \"mine\" }\n\
             [button.b]\nglyph = \"g\"\ncolor = \"mine\"\ncommand = \"c\"",
        )
        .unwrap();
        assert_eq!(config.clock.color, Color::rgb(0x010203, 50));
        let background = config.clock.background.unwrap();
        assert_eq!(background.normal.fill, Color::rgb(0x010203, 20));
        assert_eq!(background.hover.border, Color::rgb(0x010203, 50));
        let ButtonFace::Glyph { color, .. } = &config.buttons["b"].face else {
            panic!("no glyph");
        };
        assert_eq!(*color, Color::rgb(0x010203, 50));
    }

    #[test]
    fn single_keys_win_over_the_palette_and_that_over_the_theme() {
        let config = Config::parse(
            "theme = \"catppuccin-frappe\"\n[palette]\ntext = \"#111111\"\n\
             [clock]\ncolor = \"#222222\"",
        )
        .unwrap();
        assert_eq!(config.clock.color, Color::rgb(0x222222, 100));
        assert_eq!(config.tooltip.color, Color::rgb(0x111111, 100));
        // From the theme: Frappé's red.
        assert_eq!(config.calendar.weekend_color, Color::rgb(0xe78284, 100));
        assert_eq!(config.battery.critical_color, Color::rgb(0xe78284, 100));
    }

    #[test]
    fn the_accent_of_a_theme_can_be_chosen() {
        let today = |text: &str| {
            let config = Config::parse(text).unwrap();
            config.calendar.today_background.unwrap().normal.border
        };
        let frappe = "theme = \"catppuccin-frappe\"\n";
        assert_eq!(today(frappe), Color::rgb(0xca9ee6, 100));
        let blue = format!("{frappe}accent = \"blue\"");
        assert_eq!(today(&blue), Color::rgb(0x8caaee, 100));
        // The palette wins over the key.
        let own = format!("{blue}\n[palette]\naccent = \"#010101\"");
        assert_eq!(today(&own), Color::rgb(0x010101, 100));
        // The default theme has the fill in its accent.
        let config = Config::parse("accent = \"#020202\"").unwrap();
        let fill = config.taskbar.active_background.unwrap().normal.fill;
        assert_eq!(fill, Color::rgb(0x020202, 50));
    }

    #[test]
    fn a_light_theme_darkens_hovered_icons() {
        let light = Config::parse("theme = \"catppuccin-latte\"").unwrap();
        assert_eq!(light.panel.hover_icon_asb, Asb::new(100, 0, -10));
        assert_eq!(light.panel.pressed_icon_asb, Asb::new(100, 0, -25));
        let set = "theme = \"catppuccin-latte\"\n[panel]\nhover_icon_asb = [100, 0, 5]";
        let set = Config::parse(set).unwrap();
        assert_eq!(set.panel.hover_icon_asb, Asb::new(100, 0, 5));
    }

    #[test]
    fn unknown_names_of_colours_and_themes_are_errors_that_name_the_key() {
        for (text, expected) in [
            (
                "[clock]\ncolor = \"nope\"",
                "line 2: clock.color: unknown colour \"nope\"",
            ),
            (
                "[palette]\na = \"nope\"",
                "line 2: palette.a: unknown colour \"nope\"",
            ),
            (
                "accent = \"nope\"",
                "line 1: accent: unknown colour \"nope\"",
            ),
            (
                "accent = \"mauve\"",
                "line 1: accent: unknown colour \"mauve\"",
            ),
            ("[palette]\nA = \"#000000\"", "line 2: palette.A: a name is"),
            ("[palette]\na = \"a\"", "line 2: palette.a: the names refer"),
            (
                "[background.x]\nfill = \"nope\"",
                "line 2: background.x.fill: unknown",
            ),
            (
                "[background.x.pressed]\nborder = \"nope\"",
                "line 2: background.x.pressed.border: unknown",
            ),
            (
                "theme = \"frappe\"",
                "line 1: theme: unknown theme \"frappe\": built in are",
            ),
            ("theme = \"../x\"", "line 1: theme: unknown theme \"../x\""),
        ] {
            let got = error(text);
            assert!(got.contains(expected), "{text:?}: {got}");
        }
    }

    #[test]
    fn a_theme_file_beside_the_configuration_is_a_theme() {
        let dir = std::env::temp_dir().join(format!("specbar-theme-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        let theme = dir.join("themes/mine.toml");
        let config = "theme = \"mine\"";
        let load = || Config::parse_in(config, Some(&dir.join("themes")));
        let write = |text: &str| std::fs::write(&theme, text).unwrap();

        write("base = \"catppuccin-mocha\"\naccent = \"teal\"\n[palette]\ntext = \"sky\"");
        let loaded = load().unwrap();
        assert_eq!(loaded.clock.color, Color::rgb(0x89dceb, 100));
        let today = loaded.calendar.today_background.unwrap();
        assert_eq!(today.normal.border, Color::rgb(0x94e2d5, 100));
        // Without a base it starts from the default theme.
        write("[palette]\ntext = \"#030303\"");
        assert_eq!(load().unwrap().volume.color, Color::rgb(0x030303, 100));

        // It has colours and nothing else: no commands, above all.
        for (text, expected) in [
            ("[clock]\ncommand = \"x\"", "unknown field `clock`"),
            ("command = \"x\"", "unknown field `command`"),
            (
                "base = \"mine\"",
                "line 1: base: no built-in theme \"mine\"",
            ),
            (
                "[palette]\n\ntext = \"no\"",
                "line 3: palette.text: unknown colour",
            ),
            ("[palette]\ntext = 1", "invalid type"),
        ] {
            write(text);
            let got = load().unwrap_err().to_string();
            assert!(got.contains("themes/mine.toml"), "{got}");
            assert!(got.contains(expected), "{text:?}: {got}");
        }
        write(&format!("# {}", "x".repeat(70_000)));
        assert!(load().unwrap_err().to_string().contains("larger than"));
        let many: String = (0..300).map(|n| format!("c{n} = \"#000000\"\n")).collect();
        write(&format!("[palette]\n{many}"));
        assert!(load().unwrap_err().to_string().contains("more than 256"));

        // What to watch is known also while the theme is wrong or missing.
        let file = dir.join("config.toml");
        std::fs::write(&file, config).unwrap();
        assert_eq!(Config::theme_file(&file), Some(theme.clone()));
        assert!(Config::load(Some(&file)).is_err());
        std::fs::remove_file(&theme).unwrap();
        assert_eq!(Config::theme_file(&file), Some(theme));
        assert!(Config::load(Some(&file)).is_err());
        std::fs::write(&file, "theme = \"catppuccin-latte\"").unwrap();
        assert_eq!(Config::theme_file(&file), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A directory with `themes/mine.toml`, which `theme = "mine"` reads.
    fn with_theme(label: &str) -> (PathBuf, impl Fn(&str) -> Result<Config, Invalid>) {
        let name = format!("specbar-{label}-{}", std::process::id());
        let themes = std::env::temp_dir().join(name).join("themes");
        std::fs::create_dir_all(&themes).unwrap();
        let dir = themes.parent().unwrap().to_owned();
        let load = move |theme: &str| {
            std::fs::write(themes.join("mine.toml"), theme).unwrap();
            Config::parse_in("theme = \"mine\"", Some(&themes))
        };
        (dir, load)
    }

    #[test]
    fn a_copy_of_a_built_in_theme_file_is_the_same_theme() {
        let (dir, load) = with_theme("copy");
        for (name, text) in theme::BUILT_IN {
            let built_in = Config::parse(&format!("theme = \"{name}\"")).unwrap();
            assert!(load(text).unwrap() == built_in, "{name}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_theme_file_says_whether_it_is_light_or_takes_that_from_its_base() {
        let (dir, load) = with_theme("light");
        let darkens = |theme: &str| {
            let hover = load(theme).unwrap().panel.hover_icon_asb;
            assert!(hover == Asb::new(100, 0, -10) || hover == Asb::new(100, 0, 10));
            hover == Asb::new(100, 0, -10)
        };
        assert!(!darkens(""));
        assert!(darkens("light = true"));
        assert!(darkens("base = \"catppuccin-latte\""));
        assert!(!darkens("base = \"catppuccin-latte\"\nlight = false"));
        assert!(darkens("base = \"catppuccin-mocha\"\nlight = true"));

        let got = load("# mine\nlight = \"yes\"").unwrap_err().to_string();
        for expected in ["themes/mine.toml", "line 2", "light", "expected a boolean"] {
            assert!(got.contains(expected), "{expected:?}: {got}");
        }
        // Not a key of the configuration.
        assert!(error("light = true").contains("unknown field `light`"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
