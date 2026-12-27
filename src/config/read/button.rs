//! `[button.NAME]`, and the lists that name buttons.

use std::collections::BTreeMap;
use std::ops::Range;

use toml::Spanned;

use super::{Reader, given, valid_name};
use crate::config::defaults;
use crate::config::report::Help;
use crate::config::suggest::nearest;
use crate::config::tables::{FileButton, FileButtonMenu};
use crate::config::{BUTTON, Button, ButtonFace, LeftClick};
use crate::sizes::Sizes;
use crate::style::Color;
use crate::theme::Palette;

/// What is wrong with a button: the key to point at if one is at fault, what is said, and
/// whether it is that something is not there.
type Wrong = (Option<&'static str>, &'static str, bool);

impl FileButton {
    /// `colour` is that of the key `color`, already looked up.
    fn resolve(
        self,
        colour: Option<Color>,
        palette: &Palette,
        sizes: Sizes,
    ) -> (Option<Button>, Vec<Wrong>) {
        let mut wrong = Vec::new();
        let face = match (given(self.icon), self.glyph.map(|g| g.0)) {
            (Some(icon), None) => {
                if self.font.is_some() || self.color.is_some() {
                    let key = if self.font.is_some() { "font" } else { "color" };
                    wrong.push((
                        Some(key),
                        "font and color are for a glyph, not an icon",
                        false,
                    ));
                }
                Some(ButtonFace::Icon(icon))
            }
            (None, Some(text)) if !text.trim().is_empty() => {
                let (mut font, mut color) = defaults::button_glyph(palette, sizes);
                if let Some(own) = self.font {
                    own.set(&mut font);
                }
                color = colour.unwrap_or(color);
                Some(ButtonFace::Glyph { text, font, color })
            }
            (icon, glyph) => {
                let both = icon.is_some() && glyph.is_some();
                let key = both.then_some("glyph");
                wrong.push((key, "expected either icon or glyph", !both));
                None
            }
        };
        let left = match (given(self.command), self.menu) {
            (Some(command), None) => Some(LeftClick::Run(command)),
            (None, Some(FileButtonMenu::Apps)) => Some(LeftClick::Apps),
            (Some(_), Some(_)) => {
                wrong.push((Some("menu"), "command and menu exclude each other", false));
                None
            }
            (None, None) => {
                wrong.push((None, "expected a command or a menu", true));
                None
            }
        };
        let button = face.zip(left).map(|(face, left)| Button {
            face,
            left,
            middle_command: given(self.middle_command),
            right_command: given(self.right_command),
            scroll_up_command: given(self.scroll_up_command),
            scroll_down_command: given(self.scroll_down_command),
            tooltip: self.tooltip.unwrap_or_default(),
        });
        (button, wrong)
    }
}

impl Reader<'_> {
    pub(super) fn buttons(
        &self,
        tables: BTreeMap<String, Spanned<FileButton>>,
        target: &mut BTreeMap<String, Button>,
    ) {
        for (name, button) in tables {
            let at = button.span();
            let key = format!("button.{name}");
            if !valid_name(&name) {
                let at = self.key_span(&["button", &name]).unwrap_or(at);
                let what = "a name is letters, digits, \"-\" and \"_\"".into();
                self.mistake(at, &key, what);
                continue;
            }
            let button = button.into_inner();
            let colour = button
                .color
                .as_ref()
                .and_then(|value| self.lookup(&format!("{key}.color"), value));
            let (button, wrong) = button.resolve(colour, &self.palette, self.sizes);
            // What is not there may have been taken out as wrong.
            let faulty = self.faulty(&["button", &name]);
            for (field, what, absent) in wrong {
                if absent && faulty {
                    continue;
                }
                let span = field.and_then(|field| self.key_span(&["button", &name, field]));
                self.mistake(span.unwrap_or_else(|| at.clone()), &key, what.into());
            }
            if let Some(button) = button {
                target.insert(name, button);
            }
        }
    }

    /// The names of a "button:A,B", each of which must be a button.
    pub(super) fn button_names(
        &self,
        key: &str,
        at: Range<usize>,
        list: &str,
        buttons: &BTreeMap<String, Button>,
    ) -> Vec<String> {
        let names = list.split(',').map(str::trim);
        names
            .inspect(|name| {
                // One whose table is wrong has had its message.
                if !buttons.contains_key(*name) && !self.defined("button", name) {
                    let known = self.names("button");
                    let known = known.iter().map(String::as_str);
                    let help =
                        nearest(name, known).map(|meant| Help::Meant(format!("{BUTTON}{meant}")));
                    self.mistake_with(at.clone(), key, format!("no [button.{name}]"), help);
                }
            })
            .map(str::to_owned)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::config::error;
    use crate::config::{ButtonFace, Config, Item, LeftClick};

    #[test]
    fn buttons_stand_in_boxes_of_their_own_and_in_the_launcher() {
        let config = Config::parse(
            "[panel]\nitems = [\"button:shot\", \"clock\", \"button:menu, shot\"]\n\
             [launcher]\napps = [\"button:menu\", \"~/a.desktop\"]\n\
             [button.menu]\nglyph = \"M\"\ncommand = \"fuzzel\"\ntooltip = \"Start\"\n\
             [button.shot]\nicon = \"camera\"\ncommand = \"shot\"\nright_command = \"r\"\n\
             middle_command = \"\"\n",
        )
        .unwrap();
        assert_eq!(
            config.panel.items,
            [Item::Buttons(0), Item::Clock, Item::Buttons(1)]
        );
        assert_eq!(config.button_boxes, [vec!["shot"], vec!["menu", "shot"]]);
        assert_eq!(config.launcher.apps, ["button:menu", "~/a.desktop"]);
        let shot = &config.buttons["shot"];
        assert_eq!(shot.face, ButtonFace::Icon("camera".to_owned()));
        assert_eq!(shot.right_command.as_deref(), Some("r"));
        assert_eq!(shot.middle_command, None);
        let menu = &config.buttons["menu"];
        assert!(matches!(&menu.face, ButtonFace::Glyph { text, font, .. }
            if text == "M" && font.size == 20.0));
        assert_eq!(menu.tooltip, "Start");
    }

    #[test]
    fn mistakes_with_buttons_are_named() {
        let button = "[button.a]\nicon = \"i\"\ncommand = \"c\"\n";
        for (text, line, what) in [
            (
                "[panel]\nitems = [\n \"button:b\"]\n",
                "line 3",
                "panel.items: no [button.b]",
            ),
            (
                "[panel]\nitems = [\"button:a,b\"]\n",
                "line 2",
                "no [button.b]",
            ),
            ("[panel]\nitems = [\"button:\"]\n", "line 2", "no [button.]"),
            (
                "[launcher]\napps = [\"button:b\"]\n",
                "line 2",
                "launcher.apps: no [button.b]",
            ),
        ] {
            let error = error(&format!("{text}{button}"));
            assert!(
                error.contains(line) && error.contains(what),
                "{text:?}: {error}"
            );
        }
        for (table, what) in [
            ("command = \"c\"", "either icon or glyph"),
            (
                "icon = \"i\"\nglyph = \"g\"\ncommand = \"c\"",
                "either icon or glyph",
            ),
            ("glyph = \" \"\ncommand = \"c\"", "either icon or glyph"),
            ("icon = \"i\"", "expected a command"),
            ("icon = \"i\"\ncommand = \" \"", "expected a command"),
            (
                "icon = \"i\"\ncommand = \"c\"\ncolor = \"#000000\"",
                "for a glyph",
            ),
            ("icon = \"i\"\ncommand = \"c\"\nclick = \"d\"", "click"),
        ] {
            let error = error(&format!("\n[button.a]\n{table}\n"));
            assert!(error.contains(what), "{table:?}: {error}");
        }
        let error = error("\n[button.\"a b\"]\nicon = \"i\"\ncommand = \"c\"\n");
        assert!(
            error.contains("line 2") && error.contains("button.a b"),
            "{error}"
        );
    }

    #[test]
    fn a_button_runs_a_command_or_opens_the_menu() {
        let config = Config::parse(
            "[button.a]\nglyph = \"g\"\nmenu = \"apps\"\nright_command = \"r\"\n\
             [app_menu]\nwidth = 300\nlock_command = \"l\"\nshutdown_command = \"  \"\n",
        )
        .unwrap();
        assert_eq!(config.buttons["a"].left, LeftClick::Apps);
        assert_eq!(config.buttons["a"].right_command.as_deref(), Some("r"));
        assert_eq!(config.app_menu.width, 300);
        assert_eq!(config.app_menu.lock_command.as_deref(), Some("l"));
        assert_eq!(config.app_menu.shutdown_command, None);
        for (text, what) in [
            ("menu = \"apps\"\ncommand = \"c\"\n", "exclude each other"),
            ("", "a command or a menu"),
            ("menu = \"places\"\n", "apps"),
        ] {
            let text = format!("[button.a]\nglyph = \"g\"\n{text}");
            let error = Config::parse(&text).unwrap_err().to_string();
            assert!(error.contains(what), "{error}");
        }
    }
}
