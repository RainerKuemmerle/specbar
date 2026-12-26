//! `[script.NAME]`.

use std::collections::BTreeMap;
use std::time::Duration;

use toml::Spanned;

use super::{Invalid, Reader, given, glyphs, set_given, valid_name};
use crate::config::Script;
use crate::config::defaults;
use crate::config::tables::FileScript;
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
        let mut script = defaults::script(&self.palette, self.sizes, &self.backgrounds);
        script.spec.exec = given(table.exec).ok_or_else(|| fail("expected exec"))?;
        let interval = table.interval.map_or(0, |i| i.0);
        if interval == 0 && table.timeout.is_some() {
            return Err(fail("timeout is for a script with an interval"));
        }
        script.spec.interval = (interval > 0).then(|| Duration::from_secs(interval.into()));
        if let Some(timeout) = table.timeout {
            script.spec.timeout = Duration::from_secs(timeout.0.into());
        }
        for (class, value) in table.states {
            let mut found = Color::TRANSPARENT;
            self.colour(
                &format!("script.{name}.states.{class}"),
                Some(value),
                &mut found,
            )?;
            script.states.insert(class, found);
        }
        self.colour(
            &format!("script.{name}.color"),
            table.color,
            &mut script.color,
        )?;
        if let Some(n) = table.background {
            script.background = self.background(&format!("script.{name}.background"), n)?;
        }
        if let Some(icon) = table.icon {
            script.icon = icon;
        }
        let pictured = table.glyph.as_ref().is_some_and(|g| !g.0.is_empty())
            || table
                .glyphs
                .as_ref()
                .is_some_and(|g| !g.get_ref().is_empty());
        if !script.icon.is_empty() && pictured {
            return Err(fail("expected an icon or glyphs, not both"));
        }
        if let Some(list) = table.glyphs.filter(|list| !list.get_ref().is_empty()) {
            script.glyphs = glyphs(self.text, &format!("script.{name}.glyphs"), list)?;
        }
        set_given(table.translations, &mut script.translations);
        if let Some(padding) = table.padding {
            script.padding = padding.map(|p| p.0);
        }
        if let Some(font) = table.font {
            font.set(&mut script.font);
        }
        script.icon_size = table.icon_size.map_or(script.icon_size, |v| v.0);
        if let Some(glyph) = table.glyph {
            script.glyph = glyph.0;
        }
        if let Some(font) = table.glyph_font {
            font.set(&mut script.glyph_font);
        }
        script.max_lines = table.max_lines.map_or(script.max_lines, |v| v.0);
        script.max_length = table.max_length.map_or(script.max_length, |v| v.0);
        if let Some(tooltip) = table.tooltip {
            script.tooltip = tooltip;
        }
        for (value, command) in [
            (table.command, &mut script.command),
            (table.middle_command, &mut script.middle_command),
            (table.right_command, &mut script.right_command),
            (table.scroll_up_command, &mut script.scroll_up_command),
            (table.scroll_down_command, &mut script.scroll_down_command),
        ] {
            set_given(value, command);
        }
        Ok(script)
    }
}
