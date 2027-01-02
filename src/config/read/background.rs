//! `[background.NAME]`, and the keys that name one.

use std::collections::BTreeMap;

use toml::Spanned;

use super::{Named, Reader};
use crate::config::tables::{FileBackground, FilePaint};
use crate::style::{Background, Color, Paint};

impl FileBackground {
    /// `colour` resolves what the key of the given name says, if it says anything.
    fn resolve(self, colour: impl Fn(&str, Named) -> Color) -> Background {
        let or = |key: &str, value: Named, other: Color| match value {
            None => other,
            value => colour(key, value),
        };
        let normal = Paint {
            fill: or("fill", self.fill, Color::TRANSPARENT),
            border: or("border", self.border, Color::TRANSPARENT),
        };
        let over = |state: &str, file: FilePaint, base: Paint| Paint {
            fill: or(&format!("{state}.fill"), file.fill, base.fill),
            border: or(&format!("{state}.border"), file.border, base.border),
        };
        let hover = over("hover", self.hover, normal);
        Background {
            border_width: self.border_width.map_or(Background::BORDER_WIDTH, |w| w.0),
            radius: self.radius.map_or(0, |r| r.0),
            normal,
            hover,
            pressed: over("pressed", self.pressed, hover),
        }
    }
}

impl Reader<'_> {
    /// Reads `[background.NAME]` over the built-in ones.
    pub(super) fn backgrounds(&mut self, tables: BTreeMap<String, FileBackground>) {
        // The defaults refer to these names, which the file may redefine.
        for (name, background) in tables {
            let background = background.resolve(|key, value| {
                let mut found = Color::TRANSPARENT;
                self.colour(&format!("background.{name}.{key}"), value, &mut found);
                found
            });
            self.backgrounds.insert(name, background);
        }
    }

    /// The background of a key, which `target` keeps without one or with a name that there is
    /// not.
    pub(super) fn set_background(
        &self,
        key: &str,
        name: Option<Spanned<String>>,
        target: &mut Option<Background>,
    ) {
        if let Some(name) = name
            && let Some(found) = self.background(key, name)
        {
            *target = found;
        }
    }

    /// What the key `key` names: `Some(None)` for `"none"`, `None` for a name that there is not.
    pub(super) fn background(
        &self,
        key: &str,
        name: Spanned<String>,
    ) -> Option<Option<Background>> {
        if name.get_ref() == "none" {
            return Some(None);
        }
        let found = self.backgrounds.get(name.get_ref()).copied().map(Some);
        // One whose table is wrong has had its message.
        if found.is_none() && !self.defined("background", name.get_ref()) {
            let known = self.backgrounds.keys().map(String::as_str);
            let help = self.help(name.get_ref(), known.chain(["none"]));
            let what = format!("no background {:?}", name.get_ref());
            self.mistake_with(name.span(), key, what, Some(help));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use crate::config::Config;
    use crate::style::Color;

    #[test]
    fn a_background_table_replaces_the_built_in_one() {
        let config = Config::parse(
            "[background.box]\nfill = \"#102030 50\"\nhover = { border = \"#ffffff\" }\n",
        )
        .unwrap();
        let background = config.clock.background.unwrap();
        assert_eq!(background.border_width, 1);
        assert_eq!(background.normal.fill, Color::rgb(0x102030, 50));
        assert_eq!(background.normal.border, Color::TRANSPARENT);
        // hover inherits from normal, pressed from hover
        assert_eq!(background.hover.fill, background.normal.fill);
        assert_eq!(background.pressed, background.hover);
        assert_eq!(background.pressed.border, Color::rgb(0xffffff, 100));
    }

    #[test]
    fn a_radius_holds_in_every_state() {
        let config = Config::parse("[background.box]\nfill = \"#000000\"\nradius = 8\n").unwrap();
        assert_eq!(config.clock.background.unwrap().radius, 8);
        // as written without one, and in the built-in ones
        let config = Config::parse("[background.box]\nfill = \"#000000\"\n").unwrap();
        assert_eq!(config.clock.background.unwrap().radius, 0);
        assert_eq!(Config::default().tooltip.background.unwrap().radius, 0);
    }

    #[test]
    fn a_wrong_radius_is_a_mistake() {
        for bad in [
            "radius = 101",
            "radius = -1",
            "radius = 1.5",
            "radius = \"8\"",
            "hover = { radius = 8 }",
        ] {
            let error = Config::parse(&format!("[background.box]\n{bad}\n")).unwrap_err();
            assert!(error.to_string().contains("radius"), "{bad}: {error}");
        }
    }

    #[test]
    fn own_backgrounds_and_none() {
        let config = Config::parse(
            "[panel]\nbackground = \"mine\"\n[clock]\nbackground = \"none\"\n\
             [background.mine]\nfill = \"#000000\"\nborder_width = 0\n",
        )
        .unwrap();
        assert_eq!(config.panel.background.unwrap().border_width, 0);
        assert_eq!(config.clock.background, None);
    }
}
