//! What is odd in a file without mistakes, and stops nothing: what nothing uses, what does not
//! exist on this machine, and a setting that has no effect beside another. Only asked by a
//! check, as looking for fonts and icon themes takes time.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::Config;
use crate::config::defaults::builtin_backgrounds;
use crate::config::form::{self, Step};
use crate::config::report::{Finding, Source};
use crate::config::values::FontSpec;
use crate::config::{BUTTON, ClockClick, GROUP, Label, SCRIPT};
use crate::theme::Palette;

struct Warnings<'a> {
    source: &'a Rc<Source>,
    tree: DeTable<'a>,
    found: Vec<Finding>,
}

/// The value of `key` in a table.
fn get<'t, 'a>(table: &'t DeTable<'a>, key: &str) -> Option<&'t Spanned<DeValue<'a>>> {
    table.get(key)
}

fn entries<'t, 'a>(
    table: &'t DeTable<'a>,
    key: &str,
) -> impl Iterator<Item = (&'t str, Range<usize>, &'t Spanned<DeValue<'a>>)> {
    let inner = get(table, key).and_then(|v| v.get_ref().as_table());
    let inner = inner.into_iter().flat_map(|t| t.iter());
    inner.map(|(k, v)| (k.get_ref().as_ref(), k.span(), v))
}

/// The strings of the list `key` of a table, and where each is.
fn strings<'t>(
    table: Option<&'t DeTable<'_>>,
    key: &str,
) -> impl Iterator<Item = (&'t str, Range<usize>)> {
    let list = table.and_then(|t| get(t, key)?.get_ref().as_array());
    let list = list.into_iter().flat_map(|a| a.iter());
    list.filter_map(|v| Some((v.get_ref().as_str()?, v.span())))
}

fn sub<'t, 'a>(table: &'t DeTable<'a>, key: &str) -> Option<&'t DeTable<'a>> {
    get(table, key)?.get_ref().as_table()
}

fn monitors<'t, 'a>(table: &'t DeTable<'a>) -> impl Iterator<Item = &'t DeTable<'a>> {
    let list = get(table, "monitor").and_then(|v| v.get_ref().as_array());
    let list = list.into_iter().flat_map(|a| a.iter());
    list.filter_map(|v| v.get_ref().as_table())
}

/// The things that the item `entry` puts on a bar, to compare: each button of a box.
fn each(entry: &str) -> impl Iterator<Item = String> {
    let buttons = entry.strip_prefix(BUTTON);
    let own = buttons.is_none().then(|| entry.to_owned());
    let buttons = buttons.into_iter().flat_map(|list| list.split(','));
    own.into_iter()
        .chain(buttons.map(|b| format!("{BUTTON}{}", b.trim())))
}

/// Every key at any depth, with its dotted name and its value.
fn walk<'t, 'a>(
    table: &'t DeTable<'a>,
    prefix: &str,
    found: &mut impl FnMut(&str, &str, &'t Spanned<DeValue<'a>>),
) {
    for (key, value) in table {
        let key = key.get_ref().as_ref();
        let dotted = if prefix.is_empty() {
            key.to_owned()
        } else {
            format!("{prefix}.{key}")
        };
        found(&dotted, key, value);
        match value.get_ref() {
            DeValue::Table(table) => walk(table, &dotted, found),
            DeValue::Array(array) => {
                for element in array.iter() {
                    if let DeValue::Table(table) = element.get_ref() {
                        walk(table, &dotted, found);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Warnings<'_> {
    fn warn(&mut self, at: Range<usize>, key: &str, what: String) {
        self.found.push(Finding {
            source: Some(Rc::clone(self.source)),
            span: Some(at),
            key: key.to_owned(),
            what,
            help: None,
        });
    }

    /// Where the key at `path`, of keys alone, is, if the file has it.
    fn key(&self, path: &str) -> Option<Range<usize>> {
        let steps: Vec<Step> = path.split('.').map(|k| Step::Key(k.to_owned())).collect();
        form::spans(&self.tree, &steps).map(|(key, _)| key)
    }

    /// The `items` of each `[group.NAME]`, with its name.
    fn groups(&self) -> impl Iterator<Item = (&str, Vec<(&str, Range<usize>)>)> {
        entries(&self.tree, "group").map(|(name, _, table)| {
            let items = strings(table.get_ref().as_table(), "items");
            (name, items.collect())
        })
    }

    /// What is on a bar twice, where a group is involved; without one it is not remarked on.
    fn twice(&mut self) {
        let groups: BTreeMap<&str, Vec<(&str, Range<usize>)>> = self.groups().collect();
        let mut lists = vec![(
            "panel.items",
            strings(sub(&self.tree, "panel"), "items").collect::<Vec<_>>(),
        )];
        for monitor in monitors(&self.tree) {
            lists.push(("monitor.items", strings(Some(monitor), "items").collect()));
        }
        let mut found: Vec<(Range<usize>, String, String)> = Vec::new();
        let mut listed = BTreeSet::new();
        for (key, list) in &lists {
            // What an earlier entry has put on this bar, and whether through a group.
            let mut seen: BTreeMap<String, bool> = BTreeMap::new();
            for (entry, at) in list {
                let group = entry.strip_prefix(GROUP);
                let names: BTreeSet<String> = match group {
                    Some(name) => {
                        listed.insert(name);
                        let members = groups.get(name).into_iter().flatten();
                        members.flat_map(|(item, _)| each(item)).collect()
                    }
                    None => each(entry).collect(),
                };
                let again = names.iter().find(|n| {
                    seen.get(*n)
                        .is_some_and(|before| *before || group.is_some())
                });
                if let Some(name) = again {
                    let what = format!("{name:?} is on the bar twice");
                    found.push((at.clone(), (*key).to_owned(), what));
                }
                for name in names {
                    *seen.entry(name).or_default() |= group.is_some();
                }
            }
        }
        // Within one group, said once however often the group is listed.
        for name in listed {
            let mut seen = BTreeSet::new();
            for (entry, at) in groups.get(name).into_iter().flatten() {
                let again: Vec<String> = each(entry).filter(|n| !seen.insert(n.clone())).collect();
                if let Some(item) = again.first() {
                    let what = format!("{item:?} is on the bar twice");
                    found.push((at.clone(), format!("group.{name}.items"), what));
                }
            }
        }
        for (at, key, what) in found {
            self.warn(at, &key, what);
        }
    }

    /// Buttons, scripts, groups and backgrounds that nothing names.
    fn unused(&mut self) {
        let lists = [
            // Also those of a group that is not used, of which that alone is said.
            self.groups().flat_map(|(_, items)| items).collect(),
            strings(sub(&self.tree, "panel"), "items").collect::<Vec<_>>(),
            strings(sub(&self.tree, "launcher"), "apps").collect(),
            monitors(&self.tree)
                .flat_map(|m| strings(Some(m), "items"))
                .collect(),
        ];
        let mut buttons = BTreeSet::new();
        let mut scripts = BTreeSet::new();
        let mut groups = BTreeSet::new();
        for (name, _) in lists.iter().flatten() {
            if let Some(list) = name.strip_prefix(BUTTON) {
                buttons.extend(list.split(',').map(str::trim));
            } else if let Some(script) = name.strip_prefix(SCRIPT) {
                scripts.insert(script);
            } else if let Some(group) = name.strip_prefix(GROUP) {
                groups.insert(group);
            }
        }
        let mut backgrounds = BTreeSet::new();
        walk(&self.tree, "", &mut |_, key, value| {
            if key.ends_with("background")
                && let Some(name) = value.get_ref().as_str()
            {
                backgrounds.insert(name);
            }
        });
        let built_in = builtin_backgrounds(&Palette::default());
        let mut unused = Vec::new();
        for (table, used) in [
            ("button", &buttons),
            ("script", &scripts),
            ("group", &groups),
        ] {
            for (name, at, _) in entries(&self.tree, table) {
                if !used.contains(name) {
                    let how = match table {
                        "button" => "no items or launcher.apps names it",
                        _ => "no items names it",
                    };
                    unused.push((at, format!("{table}.{name}"), how));
                }
            }
        }
        for (name, at, _) in entries(&self.tree, "background") {
            if !backgrounds.contains(name) && !built_in.contains_key(name) {
                unused.push((at, format!("background.{name}"), "no key names it"));
            }
        }
        for (at, key, how) in unused {
            self.warn(at, &key, format!("is not used: {how}"));
        }
    }

    /// Fonts, the icon theme and the entries of the launcher that are not there.
    fn missing(&mut self, config: &Config, defaults: &Config) {
        let mut fonts = Vec::new();
        walk(&self.tree, "", &mut |dotted, key, value| {
            if key.ends_with("font")
                && let Some(font) = value.get_ref().as_str()
                && let Ok(font) = FontSpec::parse(font)
                && !["monospace", "sans-serif", "serif"].contains(&font.family.as_str())
            {
                fonts.push((value.span(), dotted.to_owned(), font.family));
            }
        });
        // Reading the fonts of the system takes a moment.
        if !fonts.is_empty() {
            let installed = crate::text::families();
            for (at, key, family) in fonts {
                if !installed.contains(&family) {
                    let what = format!("no font of family {family:?}: monospace is used");
                    self.warn(at, &key, what);
                }
            }
        }
        let theme = &config.panel.icon_theme;
        if *theme != defaults.panel.icon_theme
            && !theme.is_empty()
            && !crate::icons::theme::installed(theme)
            && let Some(at) = self.key("panel.icon_theme")
        {
            let what = format!("no icon theme {theme:?} is installed");
            self.warn(at, "panel.icon_theme", what);
        }
        let home = std::env::var_os("HOME");
        let apps: Vec<_> = strings(sub(&self.tree, "launcher"), "apps")
            .filter(|(app, _)| !app.starts_with(BUTTON))
            .map(|(app, at)| (app.to_owned(), at))
            .collect();
        for (app, at) in apps {
            let path = crate::launcher::expand(&app, home.as_deref());
            if let Err(e) = crate::desktop::load(Path::new(&path), "") {
                let what = format!("{app:?} cannot be used: {e}");
                self.warn(at, "launcher.apps", what);
            }
        }
    }

    /// Settings that another one leaves without effect. One that says what is the default
    /// anyway is left alone.
    fn without_effect(&mut self, config: &Config, default: &Config) {
        let mut idle: Vec<(&str, bool, &str)> = Vec::new();
        let calendar = &config.calendar;
        if calendar.week_numbers.is_none() {
            let differs = calendar.week_color != default.calendar.week_color;
            idle.push((
                "calendar.week_color",
                differs,
                "calendar.week_numbers is off",
            ));
        }
        if !calendar.grid {
            let differs = calendar.grid_color != default.calendar.grid_color;
            idle.push(("calendar.grid_color", differs, "calendar.grid is false"));
        }
        let indicator = &config.workspaces;
        if !indicator.mark_occupied {
            let differs = indicator.mark_color != default.workspaces.mark_color;
            let why = "workspaces.mark_occupied is false";
            idle.push(("workspaces.mark_color", differs, why));
        }
        if indicator.label == Label::None {
            let why = "workspaces.label is \"none\"";
            let differs = indicator.font != default.workspaces.font;
            idle.push(("workspaces.font", differs, why));
            let differs = indicator.color != default.workspaces.color;
            idle.push(("workspaces.color", differs, why));
        }
        if !config.volume.percentage {
            let differs = config.volume.percentage_font != default.volume.percentage_font;
            idle.push((
                "volume.percentage_font",
                differs,
                "volume.percentage is false",
            ));
        }
        if !config.brightness.percentage {
            let differs = config.brightness.percentage_font != default.brightness.percentage_font;
            let why = "brightness.percentage is false";
            idle.push(("brightness.percentage_font", differs, why));
        }
        if config.volume.command.is_some() {
            let differs = config.volume.mixer_command != default.volume.mixer_command;
            let why = "a click runs volume.command, so the panel with the mixer does not open";
            idle.push(("volume.mixer_command", differs, why));
        }
        if config.clock.tooltip.is_empty() {
            let differs = config.clock.tooltip_zone != default.clock.tooltip_zone
                && self.key("clock.tooltip_timezone").is_some();
            let why = "clock.tooltip is empty";
            idle.push(("clock.tooltip_timezone", differs, why));
        }
        // A command of one's own leaves no click for the calendar.
        let clock = &config.clock;
        let clicks = [&clock.command, &clock.middle_command, &clock.right_command];
        let opens = clicks.iter().any(|c| matches!(c, ClockClick::Calendar(_)));
        if !opens {
            let why = "no click of the clock opens the calendar";
            idle.push(("calendar", config.calendar != default.calendar, why));
        }
        if config.osd.show.is_empty() {
            let why = "osd.show names nothing, so there is no display";
            let (osd, was) = (&config.osd, &default.osd);
            for (key, differs) in [
                ("osd.position", osd.position != was.position),
                ("osd.margin", osd.margin != was.margin),
                ("osd.monitor", osd.monitor != was.monitor),
                ("osd.timeout", osd.timeout != was.timeout),
                ("osd.size", osd.size != was.size),
                ("osd.font", osd.font != was.font),
                ("osd.background", osd.background != was.background),
                ("osd.color", osd.color != was.color),
                ("osd.muted_color", osd.muted_color != was.muted_color),
                ("osd.bar_color", osd.bar_color != was.bar_color),
                ("osd.track_color", osd.track_color != was.track_color),
            ] {
                idle.push((key, differs, why));
            }
        }
        for (key, differs, why) in idle {
            if differs && let Some(at) = self.key(key) {
                self.warn(at, key, format!("has no effect: {why}"));
            }
        }
        if let Some(at) = self.key("accent")
            && self.key("palette.accent").is_some()
        {
            let what = "has no effect: palette.accent wins over it".into();
            self.warn(at, "accent", what);
        }
        let hidden: Vec<_> = monitors(&self.tree)
            .filter(|m| get(m, "bar").and_then(|v| v.get_ref().as_bool()) == Some(false))
            .flat_map(|m| {
                m.keys()
                    .filter(|k| ["position", "size", "items"].contains(&k.get_ref().as_ref()))
                    .map(|k| (k.span(), format!("monitor.{}", k.get_ref())))
            })
            .collect();
        for (at, key) in hidden {
            self.warn(at, &key, "has no effect: bar is false".into());
        }
    }
}

/// The warnings of a file that reads as `config`, which would be `defaults` without its keys.
pub(super) fn warnings(source: &Rc<Source>, config: &Config, defaults: &Config) -> Vec<Finding> {
    let Some(tree) = form::tree(&source.text) else {
        return Vec::new();
    };
    let mut warnings = Warnings {
        source,
        tree: tree.into_inner(),
        found: Vec::new(),
    };
    warnings.unused();
    warnings.twice();
    warnings.missing(config, defaults);
    warnings.without_effect(config, defaults);
    warnings.found
}
