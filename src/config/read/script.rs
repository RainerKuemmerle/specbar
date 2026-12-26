//! `[script.NAME]`.

use std::collections::BTreeMap;
use std::time::Duration;

use toml::Spanned;

use super::{Invalid, Reader, given, glyphs, valid_name};
use crate::config::tables::FileScript;
use crate::config::values::FontSpec;
use crate::config::{Font, Script};
use crate::script;
use crate::style::Color;

impl Reader<'_> {
    pub(super) fn scripts(
        &self,
        tables: BTreeMap<String, Spanned<FileScript>>,
        target: &mut BTreeMap<String, Script>,
    ) -> Result<(), Invalid> {
        for (name, table) in tables {
            let script = self.script(&name, table)?;
            target.insert(name, script);
        }
        Ok(())
    }

    pub(super) fn script(&self, name: &str, table: Spanned<FileScript>) -> Result<Script, Invalid> {
        let at = table.span().start;
        let table = table.into_inner();
        let fail = |what: &str| self.invalid(at, format!("script.{name}: {what}"));
        if !valid_name(name) {
            return Err(fail("a name is letters, digits, \"-\" and \"_\""));
        }
        let exec = given(table.exec).ok_or_else(|| fail("expected exec"))?;
        let interval = table.interval.map_or(0, |i| i.0);
        if interval == 0 && table.timeout.is_some() {
            return Err(fail("timeout is for a script with an interval"));
        }
        let font = |given: Option<FontSpec>, points| {
            let points = self.sizes.points(points);
            match given {
                Some(given) => given.or_points(points),
                None => Font {
                    family: "monospace".to_owned(),
                    size: points,
                },
            }
        };
        let mut states: BTreeMap<String, Color> = [
            ("good", "good"),
            ("warning", "warning"),
            ("critical", "critical"),
            // Of a value that is old.
            ("stale", "dimmed"),
            // Of less weight, but to be read.
            ("dimmed", "subtext"),
        ]
        .map(|(class, role)| (class.to_owned(), self.palette.role(role)))
        .into();
        for (class, value) in table.states {
            let mut found = Color::TRANSPARENT;
            self.colour(
                &format!("script.{name}.states.{class}"),
                Some(value),
                &mut found,
            )?;
            states.insert(class, found);
        }
        let mut color = self.palette.role("text");
        self.colour(&format!("script.{name}.color"), table.color, &mut color)?;
        let background = match table.background {
            Some(n) => self.background(&format!("script.{name}.background"), n)?,
            None => self.backgrounds.get("box").copied(),
        };
        let icon = table.icon.unwrap_or_default();
        let pictured = table.glyph.as_ref().is_some_and(|g| !g.0.is_empty())
            || table
                .glyphs
                .as_ref()
                .is_some_and(|g| !g.get_ref().is_empty());
        if !icon.is_empty() && pictured {
            return Err(fail("expected an icon or glyphs, not both"));
        }
        let glyphs = match table.glyphs {
            Some(list) if !list.get_ref().is_empty() => {
                glyphs(self.text, &format!("script.{name}.glyphs"), list)?
            }
            _ => Vec::new(),
        };
        Ok(Script {
            spec: script::Spec {
                exec,
                interval: (interval > 0).then(|| Duration::from_secs(interval.into())),
                timeout: Duration::from_secs(table.timeout.map_or(10, |t| t.0).into()),
                environment: Default::default(),
            },
            translations: given(table.translations),
            background,
            padding: table
                .padding
                .map_or([self.sizes.length(1); 2], |p| p.map(|p| p.0)),
            font: font(table.font, 9.0),
            color,
            icon,
            icon_size: table.icon_size.map_or_else(|| self.sizes.icon(20), |v| v.0),
            glyph: table.glyph.map_or_else(String::new, |g| g.0),
            glyphs,
            glyph_font: font(table.glyph_font, 15.0),
            max_lines: table.max_lines.map_or(3, |v| v.0),
            max_length: table.max_length.map_or(40, |v| v.0),
            tooltip: table.tooltip.unwrap_or_default(),
            states,
            failed_color: self.palette.role("dimmed"),
            command: given(table.command),
            middle_command: given(table.middle_command),
            right_command: given(table.right_command),
            scroll_up_command: given(table.scroll_up_command),
            scroll_down_command: given(table.scroll_down_command),
        })
    }
}
