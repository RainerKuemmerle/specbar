//! `[panel]`, `[[monitor]]` and their `items`.

use std::path::Path;

use toml::Spanned;

use super::Reader;
use crate::config::report::Help;
use crate::config::suggest::nearest;
use crate::config::tables::{FileMonitor, FilePanel};
use crate::config::{BUTTON, Config, GROUP, ITEMS, Item, Monitor, Panel, SCRIPT};
use crate::sizes::Sizes;

/// What the `items` keys read so far have listed besides the items themselves.
#[derive(Default)]
pub(super) struct Listed {
    /// See [`Config::button_boxes`].
    pub(super) boxes: Vec<Vec<String>>,
    /// See [`Config::script_items`].
    pub(super) scripts: Vec<String>,
}

impl Reader<'_> {
    /// `listed` gets the boxes of buttons and the scripts of the items.
    pub(super) fn panel(&self, panel: FilePanel, config: &mut Config, listed: &mut Listed) {
        if let Some(position) = panel.position {
            config.panel.position = position;
        }
        if let Some(width) = panel.width {
            if panel.size.is_some() {
                let what = "it is the old name of panel.size: set only one".into();
                self.mistake(width.span(), "panel.width", what);
            }
            config.panel.size = width.into_inner().0;
        }
        if let Some(size) = panel.size {
            config.panel.size = size.0;
        }
        if let Some(names) = panel.items {
            config.panel.items = self.items("panel.items", names, config, listed, false);
        }
        if let Some(padding) = panel.padding {
            config.panel.padding = padding.map(|p| p.0);
        }
        if let Some(spacing) = panel.spacing {
            config.panel.spacing = spacing.0;
        }
        if let Some(name) = panel.background
            && let Some(found) = self.background("panel.background", name)
        {
            config.panel.background = found;
        }

        if let Some(theme) = panel.icon_theme {
            config.panel.icon_theme = theme;
        }
        self.colour(
            "panel.symbolic_icon_color",
            panel.symbolic_icon_color,
            &mut config.panel.symbolic_icon_color,
        );
        if let Some(asb) = panel.hover_icon_asb {
            config.panel.hover_icon_asb = asb;
        }
        if let Some(asb) = panel.pressed_icon_asb {
            config.panel.pressed_icon_asb = asb;
        }
    }

    /// The `[[monitor]]` sections. `general` are the sizes of `[panel]`; `section` is set while the
    /// file is read for one of the sections, which needs no further reading.
    pub(super) fn monitors(
        &self,
        tables: Vec<Spanned<FileMonitor>>,
        themes: Option<&Path>,
        general: Sizes,
        section: bool,
        config: &mut Config,
        listed: &mut Listed,
    ) {
        for (place, monitor) in tables.into_iter().enumerate() {
            let at = monitor.span();
            let monitor = monitor.into_inner();
            let given = |text: Option<String>| text.filter(|t| !t.is_empty());
            let name = given(monitor.name);
            let description = given(monitor.description);
            // One of them may have been taken out as wrong.
            if name.is_none() && description.is_none() && !self.faulty_monitor(place) {
                let what = "expected a name or a description".into();
                self.mistake(at, "monitor", what);
            }
            let mut panel = config.panel.clone();
            panel.position = monitor.position.unwrap_or(panel.position);
            panel.size = monitor.size.map_or(panel.size, |s| s.0);
            if let Some(names) = monitor.items {
                panel.items = self.items("monitor.items", names, config, listed, false);
            }
            let own = Sizes {
                size: panel.size,
                horizontal: panel.position.horizontal(),
            };
            let shows = monitor.bar.unwrap_or(true);
            // A file with mistakes is read no further, and what is found is found above.
            let sized = if shows && !section && own != general && self.clean() {
                let sized = self.sized(themes, own);
                // The panel's padding and spacing follow too.
                panel = Panel {
                    position: panel.position,
                    size: panel.size,
                    items: panel.items,
                    ..sized.panel.clone()
                };
                Some(Box::new(sized))
            } else {
                None
            };
            config.monitors.push(Monitor {
                name,
                description,
                panel: shows.then_some(panel),
                sized,
            });
        }
    }

    /// What an `items` key lists; its boxes of buttons and its scripts are added to `listed`.
    /// Inside a `group`, neither the taskbar nor a group can be listed.
    pub(super) fn items(
        &self,
        key: &str,
        names: Vec<Spanned<String>>,
        config: &Config,
        listed: &mut Listed,
        group: bool,
    ) -> Vec<Item> {
        let mut items = Vec::new();
        for item in names {
            let (at, name) = (item.span(), item.into_inner());
            if group && (name == "taskbar" || name.starts_with(GROUP)) {
                let what = if name == "taskbar" {
                    "the taskbar cannot be in a group, as it fills the bar"
                } else {
                    "a group cannot be in a group"
                };
                self.mistake(at, key, what.into());
            } else if let Some(wanted) = name.strip_prefix(GROUP) {
                match config.groups.iter().position(|g| g.name == wanted) {
                    Some(n) => items.push(Item::Group(n)),
                    // One that is wrong has had its message.
                    None if self.defined("group", wanted) => {}
                    None => {
                        let known = self.names("group");
                        let help = nearest(wanted, known.iter().map(String::as_str))
                            .map(|meant| Help::Meant(format!("{GROUP}{meant}")));
                        self.mistake_with(at, key, format!("no [group.{wanted}]"), help);
                    }
                }
            } else if let Some(list) = name.strip_prefix(BUTTON) {
                let boxed = self.button_names(key, at, list, &config.buttons);
                listed.boxes.push(boxed);
                items.push(Item::Buttons(listed.boxes.len() - 1));
            } else if let Some(script) = name.strip_prefix(SCRIPT) {
                if !config.scripts.contains_key(script) && !self.defined("script", script) {
                    let known = self.names("script");
                    let known = known.iter().map(String::as_str);
                    let help =
                        nearest(script, known).map(|meant| Help::Meant(format!("{SCRIPT}{meant}")));
                    self.mistake_with(at, key, format!("no [script.{script}]"), help);
                }
                listed.scripts.push(script.to_owned());
                items.push(Item::Script(listed.scripts.len() - 1));
            } else if let Some(&(_, item)) = ITEMS.iter().find(|i| i.0 == name) {
                items.push(item);
            } else {
                let buttons = self.names("button").into_iter();
                let buttons = buttons.map(|b| format!("{BUTTON}{b}"));
                let scripts = self.names("script").into_iter();
                let scripts = scripts.map(|s| format!("{SCRIPT}{s}"));
                let groups = self.names("group").into_iter();
                let groups = groups.map(|g| format!("{GROUP}{g}")).filter(|_| !group);
                let any_group = !group && !self.names("group").is_empty();
                let own: Vec<String> = buttons.chain(scripts).chain(groups).collect();
                let known = ITEMS.iter().map(|i| i.0);
                let known = known.filter(|name| !group || *name != "taskbar");
                let help = nearest(&name, known.clone().chain(own.iter().map(String::as_str)))
                    .map(|meant| Help::Meant(meant.to_owned()));
                let help = help.unwrap_or_else(|| {
                    let other = ["\"button:NAME\"", "\"script:NAME\""];
                    let known = known.map(|name| format!("{name:?}"));
                    let other = other.map(str::to_owned).into_iter();
                    let other = other.chain(any_group.then(|| "\"group:NAME\"".to_owned()));
                    Help::Expected(known.chain(other).collect())
                });
                self.mistake_with(at, key, format!("unknown item {name:?}"), Some(help));
            }
        }
        items
    }
}

#[cfg(test)]
mod tests {
    use crate::config::error;
    use crate::config::{Config, Edge};

    #[test]
    fn a_monitor_section_needs_a_monitor_and_known_items() {
        let what = error("[[monitor]]\nname = \"\"\nsize = 3");
        assert!(what.contains("expected a name or a description"), "{what}");
        let what = error("[[monitor]]\nname = \"a\"\nitems = [\"nope\"]");
        assert!(
            what.contains("line 3:10: error: monitor.items: unknown item"),
            "{what}"
        );
    }

    #[test]
    fn the_edge_and_the_thickness() {
        let config = Config::default();
        assert_eq!((config.panel.position, config.panel.size), (Edge::Left, 42));
        // The old name still works, so that older files load unchanged.
        let old = Config::parse("[panel]\nwidth = 30\n").unwrap();
        assert!(old == Config::parse("[panel]\nsize = 30\n").unwrap());
        for (name, edge) in [
            ("left", Edge::Left),
            ("right", Edge::Right),
            ("top", Edge::Top),
            ("bottom", Edge::Bottom),
        ] {
            let text = format!("[panel]\nposition = \"{name}\"\n");
            assert_eq!(Config::parse(&text).unwrap().panel.position, edge);
        }
        // Each direction has its own lines, both in the common zone.
        let config = Config::parse(
            "[clock]\ntimezone = \"Asia/Tokyo\"\n\
             lines = [{ format = \"%H\", font = \"a 8\" }]\n",
        )
        .unwrap();
        assert_eq!(config.clock.lines_for(Edge::Right)[0].format, "%H");
        let line = &config.clock.lines_for(Edge::Bottom)[0];
        assert_eq!(line.format, "%d %b  %H:%M");
        assert_eq!(line.zone, config.clock.lines[0].zone);
        assert!(line.zone.is_some());
    }
}
