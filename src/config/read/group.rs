//! `[group.NAME]`: items that share one box.

use std::collections::BTreeMap;

use toml::Spanned;

use super::{Reader, valid_name};
use crate::config::Config;
use crate::config::defaults;
use crate::config::read::panel::Listed;
use crate::config::tables::FileGroup;

impl Reader<'_> {
    /// Reads the tables into `config.groups`, in the order of the names. Their boxes of buttons
    /// and their scripts are added to `listed`, once however many panels name a group.
    pub(super) fn groups(
        &self,
        tables: BTreeMap<String, Spanned<FileGroup>>,
        config: &mut Config,
        listed: &mut Listed,
    ) {
        for (name, table) in tables {
            let at = table.span();
            let key = format!("group.{name}");
            if !valid_name(&name) {
                let at = self.key_span(&["group", &name]).unwrap_or(at);
                let what = "a name is letters, digits, \"-\" and \"_\"".into();
                self.mistake(at, &key, what);
                continue;
            }
            let table = table.into_inner();
            let mut group = defaults::group(&name, self.sizes, &self.backgrounds);
            let items = format!("{key}.items");
            match table.items {
                Some(names) if !names.is_empty() => {
                    group.items = self.items(&items, names, config, listed, true);
                }
                // What is not there may have been taken out as wrong.
                None if self.faulty(&["group", &name]) => {}
                _ => {
                    let span = self.key_span(&["group", &name, "items"]);
                    let what = "expected at least one item".into();
                    self.mistake(span.unwrap_or(at), &items, what);
                }
            }
            if let Some(background) = table.background
                && let Some(found) = self.background(&format!("{key}.background"), background)
            {
                group.background = found;
            }
            if let Some(padding) = table.padding {
                group.padding = padding.map(|p| p.0);
            }
            if let Some(spacing) = table.spacing {
                group.spacing = spacing.0;
            }
            config.groups.push(group);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::config::{Config, Item, error};

    #[test]
    fn a_group_is_read_once_and_named_by_every_panel() {
        let config = Config::parse(
            "[panel]\nitems = [\"taskbar\", \"group:b\"]\n\
             [group.b]\nitems = [\"tray\", \"button:x\", \"script:s\", \"clock\"]\n\
             padding = [3, 4]\nspacing = 5\nbackground = \"none\"\n\
             [group.a]\nitems = [\"battery\"]\n\
             [button.x]\nglyph = \"x\"\ncommand = \"true\"\n\
             [script.s]\nexec = \"true\"\n\
             [[monitor]]\nname = \"m\"\nitems = [\"group:b\", \"group:a\"]\n",
        )
        .unwrap();
        assert_eq!(config.panel.items, [Item::Taskbar, Item::Group(1)]);
        let group = &config.groups[1];
        assert_eq!(group.name, "b");
        assert_eq!(
            group.items,
            [Item::Tray, Item::Buttons(0), Item::Script(0), Item::Clock]
        );
        assert_eq!((group.padding, group.spacing), ([3, 4], 5));
        assert_eq!(group.background, None);
        assert_eq!(config.button_boxes, [["x"]]);
        assert_eq!(config.script_items, ["s"]);
        for item in [Item::Tray, Item::Script(0), Item::Clock, Item::Battery] {
            assert!(config.shows(item), "{item:?}");
        }
        assert!(!config.shows(Item::Volume));
        let leaves: Vec<Item> = config.leaves(&config.panel).collect();
        assert_eq!(leaves.len(), 5);
        // A group that no panel names is shown by none.
        let unused = Config::parse("[group.a]\nitems = [\"volume\"]\n").unwrap();
        assert!(!unused.shows(Item::Volume));
    }

    #[test]
    fn the_box_of_a_group_follows_the_bar() {
        let file = "[group.a]\nitems = [\"clock\"]\n\
                    [[monitor]]\nname = \"m\"\nsize = 84\nitems = [\"group:a\"]\n";
        let config = Config::parse(file).unwrap();
        let of = |c: &Config| (c.groups[0].padding, c.groups[0].spacing);
        assert_eq!(of(&config), ([1, 1], 2));
        assert_eq!(of(&config.for_monitor(0)), ([2, 2], 4));
        assert!(config.groups[0].background.is_some());
    }

    #[test]
    fn what_a_group_cannot_hold_and_what_is_missing() {
        for (items, said) in [
            ("[]", "expected at least one item"),
            ("[\"taskbar\"]", "the taskbar cannot be in a group"),
            ("[\"group:a\"]", "a group cannot be in a group"),
            ("[\"clok\"]", "unknown item \"clok\""),
        ] {
            let what = error(&format!("[group.a]\nitems = {items}\n"));
            assert!(what.contains(said), "{items}: {what}");
        }
        let what = error("[group.a]\nspacing = 1\n");
        assert!(what.contains("expected at least one item"), "{what}");
        let what = error("[panel]\nitems = [\"group:stats\"]\n[group.stat]\nitems = [\"clock\"]\n");
        assert!(what.contains("no [group.stats]"), "{what}");
        assert!(what.contains("group:stat\""), "{what}");
        let report =
            Config::parse("[panel]\nitems = [\"group:a b\"]\n[group.\"a b\"]\nitems = []\n")
                .unwrap_err();
        assert_eq!(report.mistakes.len(), 1, "{report}");
        for bad in [
            "padding = [1001, 0]",
            "spacing = -1",
            "items = 3",
            "nope = 1",
        ] {
            let report = Config::parse(&format!("[group.a]\n{bad}\n")).unwrap_err();
            assert_eq!(report.mistakes.len(), 1, "{bad}: {report}");
        }
    }
}
