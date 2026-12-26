//! Reading a configuration file and checking it. The entry points are here; each table of the
//! file is read over the defaults by a method of [`Reader`], in the file of its kind.

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use toml::Spanned;

use super::Config;
use super::defaults::builtin_backgrounds;
use super::tables::File;
use super::values::Glyph;
use crate::sizes::Sizes;
use crate::style::{Background, Color};
use crate::theme::{ColorRef, Palette};
use panel::Listed;
use theme::{palette, themes_beside};

mod background;
mod button;
mod clock;
mod panel;
mod popups;
mod script;
mod status;
mod theme;
mod windows;

/// No configuration needs more than this.
const MAX_FILE: u64 = 1 << 20;

/// A colour that a key gives.
type Named = Option<Spanned<ColorRef>>;

/// A problem in the text of a configuration file.
#[derive(Debug)]
pub struct Invalid(String);

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.trim_end())
    }
}

/// What reading a table needs beside the table itself.
struct Reader<'a> {
    /// The whole file, for the line numbers of messages.
    text: &'a str,
    palette: Palette,
    /// Of the bar that the file is read for.
    sizes: Sizes,
    /// The built-in backgrounds and the file's, by name.
    backgrounds: BTreeMap<String, Background>,
}

impl Reader<'_> {
    /// A mistake at the byte `at` of the file.
    fn invalid(&self, at: usize, what: String) -> Invalid {
        invalid_at(self.text, at, what)
    }

    /// The colour of a key, which `target` keeps without one.
    fn colour(&self, key: &str, value: Named, target: &mut Color) -> Result<(), Invalid> {
        if let Some(value) = value {
            *target = self
                .palette
                .get(value.get_ref())
                .map_err(|e| self.invalid(value.span().start, format!("{key}: {e}")))?;
        }
        Ok(())
    }

    fn language(
        &self,
        language: Option<Spanned<String>>,
        target: &mut String,
    ) -> Result<(), Invalid> {
        if let Some(language) = language {
            if !crate::i18n::valid(language.get_ref()) {
                let what = format!(
                    "language: expected a code such as \"de\" or \"pt_BR\", not {:?}",
                    language.get_ref()
                );
                return Err(self.invalid(language.span().start, what));
            }
            *target = language.into_inner();
        }
        Ok(())
    }
}

impl Config {
    /// Parses the text of a file. Errors name the line and key. Themes of files are not found.
    pub fn parse(text: &str) -> Result<Self, Invalid> {
        Self::parse_in(text, None)
    }

    /// [`Self::parse`] with the directory of the theme files.
    pub fn parse_in(text: &str, themes: Option<&Path>) -> Result<Self, Invalid> {
        Self::build(text, themes, None)
    }

    /// The defaults for a bar of `section`, or else of `[panel]`, with the file over them. With
    /// no `section`, also the same for each `[[monitor]]` whose bar is of another size.
    ///
    /// The order of the tables here is the order of the checks: of several mistakes of meaning
    /// the one found first is told.
    fn build(text: &str, themes: Option<&Path>, section: Option<Sizes>) -> Result<Self, Invalid> {
        let file: File = toml::from_str(text).map_err(|e| Invalid(e.to_string()))?;
        let palette = palette(text, themes, file.theme, file.accent, file.palette)?;
        let thickness = file.panel.size.map(|s| s.0);
        let width = file.panel.width.as_ref().map(|w| w.get_ref().0);
        let general = Sizes {
            size: thickness.or(width).unwrap_or(Sizes::default().size),
            horizontal: file.panel.position.unwrap_or_default().horizontal(),
        };
        let sizes = section.unwrap_or(general);
        let mut config = Self::themed(&palette, sizes);
        let mut reader = Reader {
            text,
            sizes,
            backgrounds: builtin_backgrounds(&palette),
            palette,
        };
        reader.language(file.language, &mut config.language)?;
        reader.backgrounds(file.background)?;
        config.set_default_backgrounds(&reader.backgrounds);
        reader.buttons(file.button, &mut config.buttons)?;
        reader.scripts(file.script, &mut config.scripts)?;
        let mut listed = Listed::default();
        reader.panel(file.panel, &mut config, &mut listed)?;
        // After the general panel, which a section starts from.
        reader.monitors(
            file.monitor,
            themes,
            general,
            section.is_some(),
            &mut config,
            &mut listed,
        )?;
        config.button_boxes = listed.boxes;
        config.script_items = listed.scripts;
        reader.battery(file.battery, &mut config.battery)?;
        reader.volume(file.volume, &mut config.volume)?;
        reader.microphone_in_use(file.microphone_in_use, &mut config.microphone_in_use)?;
        reader.brightness(file.brightness, &mut config.brightness)?;
        reader.osd(file.osd, &mut config.osd)?;
        reader.keep_awake(file.keep_awake, &mut config.keep_awake)?;
        reader.keyboard_layout(file.keyboard_layout, &mut config.keyboard_layout)?;
        reader.media(file.media, &mut config.media)?;
        reader.menu(file.menu, &mut config.menu)?;
        reader.app_menu(file.app_menu, &mut config.app_menu);
        reader.workspaces(file.workspaces, &mut config.workspaces)?;
        reader.tray(file.tray, &mut config.tray)?;
        reader.tooltip(file.tooltip, &mut config.tooltip)?;
        reader.taskbar(file.taskbar, &mut config.taskbar)?;
        reader.launcher(file.launcher, &config.buttons, &mut config.launcher)?;
        let common = reader.clock(file.clock, &mut config.clock)?;
        reader.calendar(file.calendar, &common, &config.clock, &mut config.calendar)?;
        Ok(config)
    }

    /// The file that [`Self::load`] reads.
    pub fn file(explicit: Option<&Path>) -> Option<PathBuf> {
        explicit.map(Path::to_owned).or_else(default_path)
    }

    /// Loads `explicit`, or else the default file if there is one.
    pub fn load(explicit: Option<&Path>) -> Result<Self, String> {
        let (path, required) = match explicit {
            Some(path) => (path.to_owned(), true),
            None => match default_path() {
                Some(path) => (path, false),
                None => return Ok(Self::default()),
            },
        };
        let report = |e: &dyn fmt::Display| format!("{}: {e}", path.display());
        match read(&path) {
            Ok(text) => Self::parse_in(&text, Some(&themes_beside(&path))).map_err(|e| report(&e)),
            Err(e) if !required && e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(report(&e)),
        }
    }
}

/// A command that a key gives; `None` for one that says nothing.
fn given(command: Option<String>) -> Option<String> {
    command.filter(|c| !c.trim().is_empty())
}

/// Puts into `target` what a key says, `None` for nothing but spaces. Without the key it keeps
/// its default.
fn set_given(value: Option<String>, target: &mut Option<String>) {
    if value.is_some() {
        *target = given(value);
    }
}

/// Whether a button or a script may be called this.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The glyphs of a level.
fn glyphs(text: &str, key: &str, icons: Spanned<Vec<Glyph>>) -> Result<Vec<String>, Invalid> {
    if !(1..=101).contains(&icons.get_ref().len()) {
        let what = format!("{key}: expected 1 to 101 glyphs");
        return Err(invalid_at(text, icons.span().start, what));
    }
    Ok(icons.into_inner().into_iter().map(|g| g.0).collect())
}

fn invalid_at(text: &str, offset: usize, what: String) -> Invalid {
    let line = 1 + text[..offset.min(text.len())].matches('\n').count();
    Invalid(format!("line {line}: {what}"))
}

fn read(path: &Path) -> io::Result<String> {
    String::from_utf8(crate::file::read(path, MAX_FILE)?)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// `$XDG_CONFIG_HOME/specbar/config.toml`, or `~/.config/specbar/config.toml`.
fn default_path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".config")))?;
    Some(dir.join("specbar/config.toml"))
}

#[cfg(test)]
mod tests {
    use crate::config::Config;
    use std::path::Path;

    #[test]
    fn a_missing_explicit_file_is_an_error() {
        let error = Config::load(Some(Path::new("/nonexistent/specbar.toml"))).unwrap_err();
        assert!(error.starts_with("/nonexistent/specbar.toml: "), "{error}");
        assert!(Config::load(Some(Path::new("/dev/zero"))).is_err());
    }
}
