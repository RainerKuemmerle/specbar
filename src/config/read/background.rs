//! `[background.NAME]`, and the keys that name one.

use std::collections::BTreeMap;

use toml::Spanned;

use super::{Invalid, Named, Reader};
use crate::config::tables::{FileBackground, FilePaint};
use crate::style::{Background, Color, Paint};

impl FileBackground {
    /// `colour` resolves what the key of the given name says, if it says anything.
    fn resolve(
        self,
        colour: impl Fn(&str, Named) -> Result<Color, Invalid>,
    ) -> Result<Background, Invalid> {
        let or = |key: &str, value: Named, other: Color| match value {
            None => Ok(other),
            value => colour(key, value),
        };
        let normal = Paint {
            fill: or("fill", self.fill, Color::TRANSPARENT)?,
            border: or("border", self.border, Color::TRANSPARENT)?,
        };
        let over = |state: &str, file: FilePaint, base: Paint| {
            Ok::<_, Invalid>(Paint {
                fill: or(&format!("{state}.fill"), file.fill, base.fill)?,
                border: or(&format!("{state}.border"), file.border, base.border)?,
            })
        };
        let hover = over("hover", self.hover, normal)?;
        Ok(Background {
            border_width: self.border_width.map_or(Background::BORDER_WIDTH, |w| w.0),
            normal,
            hover,
            pressed: over("pressed", self.pressed, hover)?,
        })
    }
}

impl Reader<'_> {
    /// Reads `[background.NAME]` over the built-in ones.
    pub(super) fn backgrounds(
        &mut self,
        tables: BTreeMap<String, FileBackground>,
    ) -> Result<(), Invalid> {
        // The defaults refer to these names, which the file may redefine.
        for (name, background) in tables {
            let background = background.resolve(|key, value| {
                let mut found = Color::TRANSPARENT;
                self.colour(&format!("background.{name}.{key}"), value, &mut found)?;
                Ok(found)
            })?;
            self.backgrounds.insert(name, background);
        }
        Ok(())
    }

    /// The background that the key `key` names; `None` for `"none"`.
    pub(super) fn background(
        &self,
        key: &str,
        name: Spanned<String>,
    ) -> Result<Option<Background>, Invalid> {
        if name.get_ref() == "none" {
            return Ok(None);
        }
        self.backgrounds
            .get(name.get_ref())
            .copied()
            .map(Some)
            .ok_or_else(|| {
                self.invalid(
                    name.span().start,
                    format!("{key}: no background {:?}", name.get_ref()),
                )
            })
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
