//! `[button.NAME]`, and the lists that name buttons.

use std::collections::BTreeMap;

use toml::Spanned;

use super::{Invalid, Reader, given, valid_name};
use crate::config::tables::{FileButton, FileButtonMenu};
use crate::config::{Button, ButtonFace, Font, LeftClick};
use crate::sizes::Sizes;
use crate::theme::Palette;

impl FileButton {
    fn resolve(self, palette: &Palette, sizes: Sizes) -> Result<Button, String> {
        let face = match (given(self.icon), self.glyph.map(|g| g.0)) {
            (Some(icon), None) => {
                if self.font.is_some() || self.color.is_some() {
                    return Err("font and color are for a glyph, not an icon".into());
                }
                ButtonFace::Icon(icon)
            }
            (None, Some(text)) if !text.trim().is_empty() => ButtonFace::Glyph {
                text,
                font: {
                    let points = sizes.points(20.0);
                    match self.font {
                        Some(font) => font.or_points(points),
                        None => Font {
                            family: "monospace".to_owned(),
                            size: points,
                        },
                    }
                },
                color: match self.color {
                    Some(color) => palette
                        .get(color.get_ref())
                        .map_err(|e| format!("color: {e}"))?,
                    None => palette.role("text"),
                },
            },
            _ => return Err("expected either icon or glyph".into()),
        };
        let left = match (given(self.command), self.menu) {
            (Some(command), None) => LeftClick::Run(command),
            (None, Some(FileButtonMenu::Apps)) => LeftClick::Apps,
            (Some(_), Some(_)) => return Err("command and menu exclude each other".into()),
            (None, None) => return Err("expected a command or a menu".into()),
        };
        Ok(Button {
            face,
            left,
            middle_command: given(self.middle_command),
            right_command: given(self.right_command),
            scroll_up_command: given(self.scroll_up_command),
            scroll_down_command: given(self.scroll_down_command),
            tooltip: self.tooltip.unwrap_or_default(),
        })
    }
}

impl Reader<'_> {
    pub(super) fn buttons(
        &self,
        tables: BTreeMap<String, Spanned<FileButton>>,
        target: &mut BTreeMap<String, Button>,
    ) -> Result<(), Invalid> {
        for (name, button) in tables {
            let at = button.span().start;
            let button = if valid_name(&name) {
                button.into_inner().resolve(&self.palette, self.sizes)
            } else {
                Err("a name is letters, digits, \"-\" and \"_\"".to_owned())
            };
            let button = button.map_err(|e| self.invalid(at, format!("button.{name}: {e}")))?;
            target.insert(name, button);
        }
        Ok(())
    }

    /// The names of a "button:A,B", each of which must be a button.
    pub(super) fn button_names(
        &self,
        key: &str,
        at: usize,
        list: &str,
        buttons: &BTreeMap<String, Button>,
    ) -> Result<Vec<String>, Invalid> {
        list.split(',')
            .map(|name| {
                let name = name.trim();
                if buttons.contains_key(name) {
                    Ok(name.to_owned())
                } else {
                    let what = format!("{key}: no [button.{name}]");
                    Err(self.invalid(at, what))
                }
            })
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
