//! Reading a configuration file and checking it. The entry points are here; each table of the
//! file is read over the defaults by a method of [`Reader`], in the file of its kind. A method
//! that finds a mistake says so with [`Reader::mistake`] and goes on with what it had, so that
//! every mistake of a file is found.

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use toml::Spanned;
use toml::de::DeTable;

use super::Config;
use super::defaults::builtin_backgrounds;
use super::form::{self, Fault, Step, dotted};
use super::report::{Finding, Help, Report, Source};
use super::shape;
use super::suggest::nearest;
use super::tables::File;
use super::values::{Bounded, Glyph};
use crate::sizes::Sizes;
use crate::style::{Background, Color};
use crate::theme::{ColorRef, Palette};
use panel::Listed;
use theme::{Colours, palette, themes_beside};

mod background;
mod button;
mod check;
mod clock;
mod group;
mod panel;
mod popups;
mod script;
mod status;
mod theme;
mod warn;
mod windows;

pub use check::Checked;

/// No configuration needs more than this.
const MAX_FILE: u64 = 1 << 20;

/// A colour that a key gives.
type Named = Option<Spanned<ColorRef>>;

/// What is wrong with the text of a configuration file, or of its theme file.
pub type Invalid = Report;

/// What reading a table needs beside the table itself.
struct Reader<'a> {
    /// The file that is read.
    source: &'a Rc<Source>,
    /// Its mistakes of form.
    faults: &'a [Fault],
    /// Its tree, read when first asked for: only for a file with a mistake.
    tree: OnceCell<Option<Spanned<DeTable<'a>>>>,
    palette: Palette,
    /// The theme could not be read, so that a colour may be missing for that reason.
    theme_broken: bool,
    /// Of the bar that the file is read for.
    sizes: Sizes,
    /// The built-in backgrounds and the file's, by name.
    backgrounds: BTreeMap<String, Background>,
    /// The mistakes of meaning.
    found: RefCell<Vec<Finding>>,
}

/// What a file says and what is wrong with it.
struct Built {
    /// Of no use with mistakes; `None` after a syntax error.
    config: Option<Config>,
    mistakes: Vec<Finding>,
    /// There are more than were looked for.
    more: bool,
    /// For what the file's values are compared with.
    defaults: Option<Defaults>,
}

/// What the defaults of a file are made of: its colours, sizes and backgrounds.
struct Defaults {
    palette: Palette,
    sizes: Sizes,
    backgrounds: BTreeMap<String, Background>,
}

impl Defaults {
    /// The configuration that the file would give without its keys.
    fn config(&self) -> Config {
        let mut config = Config::themed(&self.palette, self.sizes);
        config.set_default_backgrounds(&self.backgrounds);
        config
    }
}

/// What serde says of a mistake of form, in the words of the other messages.
fn form_finding(source: &Rc<Source>, key: String, fault: &Fault) -> Finding {
    let message = fault.message.as_str();
    let (what, help) = if let Some(rest) = message.strip_prefix("unknown field `") {
        let name = rest.split('`').next().unwrap_or_default();
        let known = form::backticked(message).split_off(1);
        let help = nearest(name, known.iter().map(String::as_str))
            .map(|meant| Help::Meant(meant.to_owned()))
            .or_else(|| elsewhere(name))
            .or_else(|| (!known.is_empty()).then_some(Help::Expected(known)));
        (format!("unknown key {name:?}"), help)
    } else if let Some(rest) = message.strip_prefix("unknown variant `") {
        let name = rest.split('`').next().unwrap_or_default();
        let known = form::backticked(message).split_off(1);
        let help = match nearest(name, known.iter().map(String::as_str)) {
            Some(meant) => Help::Meant(meant.to_owned()),
            None => Help::Expected(known.iter().map(|k| format!("{k:?}")).collect()),
        };
        (format!("unknown value {name:?}"), Some(help))
    } else {
        (plain_words(message), None)
    };
    Finding {
        source: Some(Rc::clone(source)),
        span: Some(fault.span.clone()),
        key,
        what,
        help,
    }
}

/// The one table that has the key `name`, if only one has: a key in the wrong table.
fn elsewhere(name: &str) -> Option<Help> {
    let mut tables = shape::tables_with(name);
    (tables.len() == 1).then(|| Help::KeyOf(tables.remove(0)))
}

/// serde's names of types in words of the file.
fn plain_words(message: &str) -> String {
    if let Some(rest) = message.strip_prefix("invalid type: ")
        && let Some((got, expected)) = rest.rsplit_once(", expected ")
    {
        // The value is in the line that is shown.
        let got = got.split([' ', ':']).next().unwrap_or(got);
        let got = if got == "floating" {
            "floating point"
        } else {
            got
        };
        let got = got
            .replacen("integer", "a whole number", 1)
            .replacen("floating point", "a number with a fraction", 1)
            .replacen("string", "a string", 1)
            .replacen("boolean", "true or false", 1)
            .replacen("sequence", "a list", 1)
            .replacen("map", "a table", 1);
        let expected = match expected {
            "i64" | "u32" => "a whole number",
            "f32" => "a number",
            "a boolean" => "true or false",
            "a sequence" => "a list",
            expected if expected.starts_with("an array of length ") => expected,
            expected if expected.starts_with("struct ") || expected == "a map" => "a table",
            expected => expected,
        };
        return format!("expected {expected}, not {got}");
    }
    if let Some(rest) = message.strip_prefix("invalid length ")
        && let Some((got, expected)) = rest.split_once(", expected an array of length ")
    {
        return format!("expected a list of {expected} values, not {got}");
    }
    if let Some(field) = message.strip_prefix("missing field ") {
        return format!("expected the key {field}");
    }
    message.to_owned()
}

impl<'a> Reader<'a> {
    fn tree(&self) -> Option<&DeTable<'a>> {
        let tree = self.tree.get_or_init(|| form::tree(&self.source.text));
        tree.as_ref().map(Spanned::get_ref)
    }

    /// Where the key at `path`, of keys alone, is.
    fn key_span(&self, path: &[&str]) -> Option<Range<usize>> {
        let path: Vec<Step> = path.iter().map(|k| Step::Key((*k).to_owned())).collect();
        form::spans(self.tree()?, &path).map(|(key, value)| {
            // A table's own place is where a key points.
            if path.len() > 2 { value } else { key }
        })
    }

    /// Whether the file has an entry `name` in the table `table`, also one that is wrong.
    fn defined(&self, table: &str, name: &str) -> bool {
        let path = [Step::Key(table.to_owned()), Step::Key(name.to_owned())];
        self.tree()
            .is_some_and(|tree| form::spans(tree, &path).is_some())
    }

    /// The names of the entries of `[table.NAME]`, also of those that are wrong.
    fn names(&self, table: &str) -> Vec<String> {
        let entries = self.tree().and_then(|tree| tree.get(table));
        let entries = entries.and_then(|value| value.get_ref().as_table());
        let names = entries.into_iter().flat_map(|entries| entries.keys());
        names.map(|name| name.get_ref().to_string()).collect()
    }

    /// Whether something at or below `path` is wrong in its form.
    fn faulty(&self, path: &[&str]) -> bool {
        self.faults.iter().any(|fault| {
            let mut steps = fault.path.iter();
            path.iter()
                .all(|key| matches!(steps.next(), Some(Step::Key(k)) if k == key))
        })
    }

    /// The same for the `[[monitor]]` at `place`.
    fn faulty_monitor(&self, place: usize) -> bool {
        self.faults.iter().any(|fault| {
            matches!(fault.path.as_slice(),
                [Step::Key(k), Step::At(n), ..] if k == "monitor" && *n == place)
        })
    }

    /// Whether nothing is wrong so far.
    fn clean(&self) -> bool {
        self.faults.is_empty() && self.found.borrow().is_empty()
    }

    /// A mistake of the key `key`, at `at` in the file.
    fn mistake(&self, at: Range<usize>, key: &str, what: String) {
        self.mistake_with(at, key, what, None);
    }

    fn mistake_with(&self, at: Range<usize>, key: &str, what: String, help: Option<Help>) {
        let mut found = self.found.borrow_mut();
        if found.len() <= form::MAX_FOUND {
            found.push(Finding {
                source: Some(Rc::clone(self.source)),
                span: Some(at),
                key: key.to_owned(),
                what,
                help,
            });
        }
    }

    /// What to say of `name`, which is none of `known`.
    fn help<'n>(&self, name: &str, known: impl Iterator<Item = &'n str> + Clone) -> Help {
        match nearest(name, known.clone()) {
            Some(meant) => Help::Meant(meant.to_owned()),
            None => Help::Expected(known.map(str::to_owned).collect()),
        }
    }

    /// The colour that the value of the key `key` names.
    fn lookup(&self, key: &str, value: &Spanned<ColorRef>) -> Option<Color> {
        match self.palette.get(value.get_ref()) {
            Ok(colour) => Some(colour),
            Err(what) => {
                let name = match value.get_ref() {
                    ColorRef::Name(name, _) => name.as_str(),
                    ColorRef::Literal(_) => "",
                };
                // Of a theme that is broken or an entry that is wrong, this follows.
                if !self.theme_broken && !self.defined("palette", name) {
                    let help = self.help(name, self.palette.names());
                    self.mistake_with(value.span(), key, what, Some(help));
                }
                None
            }
        }
    }

    /// The colour of a key, which `target` keeps without one.
    fn colour(&self, key: &str, value: Named, target: &mut Color) {
        if let Some(value) = value
            && let Some(colour) = self.lookup(key, &value)
        {
            *target = colour;
        }
    }

    fn language(&self, language: Option<Spanned<String>>, target: &mut String) {
        if let Some(language) = language {
            if crate::i18n::valid(language.get_ref()) {
                *target = language.into_inner();
            } else {
                let what = format!(
                    "expected a code such as \"de\" or \"pt_BR\", not {:?}",
                    language.get_ref()
                );
                self.mistake(language.span(), "language", what);
            }
        }
    }

    /// The glyphs of a level.
    fn glyphs(&self, key: &str, icons: Spanned<Vec<Glyph>>) -> Option<Vec<String>> {
        if !(1..=101).contains(&icons.get_ref().len()) {
            self.mistake(icons.span(), key, "expected 1 to 101 glyphs".into());
            return None;
        }
        Some(icons.into_inner().into_iter().map(|g| g.0).collect())
    }

    /// The file read for a bar of other sizes than `[panel]`'s; only asked of a file without
    /// mistakes, which there are none to find in then.
    fn sized(&self, themes: Option<&Path>, sizes: Sizes) -> Config {
        let built = Config::build(self.source, themes, Some(sizes));
        self.found.borrow_mut().extend(built.mistakes);
        built.config.unwrap_or_default()
    }
}

impl Config {
    /// Parses the text of a file. Errors name the line and key. Themes of files are not found.
    pub fn parse(text: &str) -> Result<Self, Invalid> {
        Self::parse_in(text, None)
    }

    /// [`Self::parse`] with the directory of the theme files.
    pub fn parse_in(text: &str, themes: Option<&Path>) -> Result<Self, Invalid> {
        let source = Rc::new(Source {
            path: None,
            text: text.to_owned(),
        });
        Self::from_source(&source, themes)
    }

    fn from_source(source: &Rc<Source>, themes: Option<&Path>) -> Result<Self, Invalid> {
        let built = Self::build(source, themes, None);
        match built.config {
            Some(config) if built.mistakes.is_empty() => Ok(config),
            _ => {
                let mut report = Report {
                    mistakes: built.mistakes,
                    more: built.more,
                    ..Report::default()
                };
                Report::order(&mut report.mistakes);
                Err(report)
            }
        }
    }

    /// The defaults for a bar of `section`, or else of `[panel]`, with the file over them. With
    /// no `section`, also the same for each `[[monitor]]` whose bar is of another size.
    fn build(source: &Rc<Source>, themes: Option<&Path>, section: Option<Sizes>) -> Built {
        let form::Read {
            value,
            faults,
            more,
        } = form::read::<File>(&source.text);
        let form = faults
            .iter()
            .map(|fault| form_finding(source, dotted(&fault.path), fault));
        let mut mistakes: Vec<Finding> = form.collect();
        let Some(file) = value else {
            return Built {
                config: None,
                mistakes,
                more,
                defaults: None,
            };
        };
        let tree = OnceCell::new();
        let has = |name: &str| {
            let path = [Step::Key("palette".into()), Step::Key(name.to_owned())];
            let tree = tree.get_or_init(|| form::tree(&source.text));
            tree.as_ref()
                .is_some_and(|tree| form::spans(tree.get_ref(), &path).is_some())
        };
        let Colours {
            palette,
            mistakes: of_colours,
            broken,
        } = palette(source, themes, file.theme, file.accent, file.palette, has);
        mistakes.extend(of_colours);
        let thickness = file.panel.size.map(|s| s.0);
        let width = file.panel.width.as_ref().map(|w| w.get_ref().0);
        let general = Sizes {
            size: thickness.or(width).unwrap_or(Sizes::default().size),
            horizontal: file.panel.position.unwrap_or_default().horizontal(),
        };
        let sizes = section.unwrap_or(general);
        let mut config = Self::themed(&palette, sizes);
        let mut reader = Reader {
            source,
            faults: &faults,
            tree,
            sizes,
            theme_broken: broken || faults.iter().any(|f| dotted(&f.path) == "theme"),
            backgrounds: builtin_backgrounds(&palette),
            palette,
            found: RefCell::default(),
        };
        reader.language(file.language, &mut config.language);
        reader.backgrounds(file.background);
        config.set_default_backgrounds(&reader.backgrounds);
        reader.buttons(file.button, &mut config.buttons);
        reader.scripts(file.script, &mut config.scripts);
        let mut listed = Listed::default();
        // Before the panels, which name them.
        reader.groups(file.group, &mut config, &mut listed);
        reader.panel(file.panel, &mut config, &mut listed);
        // After the general panel, which a section starts from.
        reader.monitors(
            file.monitor,
            themes,
            general,
            section.is_some(),
            &mut config,
            &mut listed,
        );
        config.button_boxes = listed.boxes;
        config.script_items = listed.scripts;
        reader.battery(file.battery, &mut config.battery);
        reader.volume(file.volume, &mut config.volume);
        reader.microphone_in_use(file.microphone_in_use, &mut config.microphone_in_use);
        reader.brightness(file.brightness, &mut config.brightness);
        reader.osd(file.osd, &mut config.osd);
        reader.keep_awake(file.keep_awake, &mut config.keep_awake);
        reader.keyboard_layout(file.keyboard_layout, &mut config.keyboard_layout);
        reader.media(file.media, &mut config.media);
        reader.menu(file.menu, &mut config.menu);
        reader.app_menu(file.app_menu, &mut config.app_menu);
        reader.workspaces(file.workspaces, &mut config.workspaces);
        reader.tray(file.tray, &mut config.tray);
        reader.tooltip(file.tooltip, &mut config.tooltip);
        reader.taskbar(file.taskbar, &mut config.taskbar);
        reader.launcher(file.launcher, &config.buttons, &mut config.launcher);
        let common = reader.clock(file.clock, &mut config.clock);
        reader.calendar(file.calendar, &common, &config.clock, &mut config.calendar);
        mistakes.extend(reader.found.into_inner());
        Built {
            config: Some(config),
            mistakes,
            more,
            defaults: Some(Defaults {
                palette: reader.palette,
                sizes,
                backgrounds: reader.backgrounds,
            }),
        }
    }

    /// The file that [`Self::load`] reads.
    pub fn file(explicit: Option<&Path>) -> Option<PathBuf> {
        explicit.map(Path::to_owned).or_else(default_path)
    }

    /// Loads `explicit`, or else the default file if there is one.
    pub fn load(explicit: Option<&Path>) -> Result<Self, Invalid> {
        let (path, required) = match explicit {
            Some(path) => (path.to_owned(), true),
            None => match default_path() {
                Some(path) => (path, false),
                None => return Ok(Self::default()),
            },
        };
        match read_source(&path) {
            Ok(source) => Self::from_source(&source, Some(&themes_beside(&path))),
            Err((e, _)) if !required && e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err((_, finding)) => Err(Report {
                mistakes: vec![*finding],
                ..Report::default()
            }),
        }
    }
}

/// The text of the file at `path`, or why there is none, also as a mistake to report.
fn read_source(path: &Path) -> Result<Rc<Source>, (io::Error, Box<Finding>)> {
    let source = |text| {
        Rc::new(Source {
            path: Some(path.to_owned()),
            text,
        })
    };
    let fail = |text: String, span: Option<Range<usize>>, e: io::Error, what: String| {
        let finding = Finding {
            source: Some(source(text)),
            span,
            key: String::new(),
            what,
            help: None,
        };
        (e, Box::new(finding))
    };
    match crate::file::read(path, MAX_FILE).map(String::from_utf8) {
        Ok(Ok(text)) => Ok(source(text)),
        Ok(Err(e)) => {
            let at = e.utf8_error().valid_up_to();
            let text = String::from_utf8_lossy(e.as_bytes()).into_owned();
            let e = io::Error::new(io::ErrorKind::InvalidData, e);
            Err(fail(text, Some(at..at + 1), e, "not UTF-8".into()))
        }
        Err(e) => {
            let what = e.to_string();
            Err(fail(String::new(), None, e, what))
        }
    }
}

/// A command that a key gives; `None` for one that says nothing.
fn given(command: Option<String>) -> Option<String> {
    command.filter(|c| !c.trim().is_empty())
}

fn set_padding(value: Option<[Bounded<0, 1000>; 2]>, target: &mut [u32; 2]) {
    if let Some(padding) = value {
        *target = padding.map(|p| p.0);
    }
}

fn set_glyph(value: Option<Glyph>, target: &mut String) {
    if let Some(glyph) = value {
        *target = glyph.0;
    }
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
        let error = error.to_string();
        assert!(error.starts_with("/nonexistent/specbar.toml: "), "{error}");
        assert!(Config::load(Some(Path::new("/dev/zero"))).is_err());
    }
}
