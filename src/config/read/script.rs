//! `[script.NAME]`.

use std::collections::BTreeMap;
use std::time::Duration;

use toml::Spanned;

use super::{Reader, given, set_given, valid_name};
use crate::config::Script;
use crate::config::defaults;
use crate::config::tables::FileScript;
use crate::style::Color;

impl Reader<'_> {
    pub(super) fn scripts(
        &self,
        tables: BTreeMap<String, Spanned<FileScript>>,
        target: &mut BTreeMap<String, Script>,
    ) {
        for (name, table) in tables {
            let script = self.script(&name, table);
            target.insert(name, script);
        }
    }

    fn script(&self, name: &str, table: Spanned<FileScript>) -> Script {
        let at = table.span();
        let table = table.into_inner();
        // At the key at fault, or else at the table.
        let fail = |field: &str, what: &str| {
            let span = self.key_span(&["script", name, field]);
            let span = span.unwrap_or_else(|| at.clone());
            self.mistake(span, &format!("script.{name}"), what.into());
        };
        if !valid_name(name) {
            let span = self.key_span(&["script", name]);
            let what = "a name is letters, digits, \"-\" and \"_\"".into();
            self.mistake(
                span.unwrap_or_else(|| at.clone()),
                &format!("script.{name}"),
                what,
            );
        }
        let mut script = defaults::script(&self.palette, self.sizes, &self.backgrounds);
        let exec = given(table.exec);
        if exec.is_none() && !self.faulty(&["script", name, "exec"]) {
            fail("exec", "expected exec");
        }
        script.spec.exec = exec.unwrap_or_default();
        let interval = table.interval.map_or(0, |i| i.0);
        if interval == 0 && table.timeout.is_some() && !self.faulty(&["script", name, "interval"]) {
            fail("timeout", "timeout is for a script with an interval");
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
            );
            script.states.insert(class, found);
        }
        self.colour(
            &format!("script.{name}.color"),
            table.color,
            &mut script.color,
        );
        if let Some(n) = table.background
            && let Some(found) = self.background(&format!("script.{name}.background"), n)
        {
            script.background = found;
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
            let field = if table.glyphs.is_some() {
                "glyphs"
            } else {
                "glyph"
            };
            fail(field, "expected an icon or glyphs, not both");
        }
        if let Some(list) = table.glyphs.filter(|list| !list.get_ref().is_empty())
            && let Some(glyphs) = self.glyphs(&format!("script.{name}.glyphs"), list)
        {
            script.glyphs = glyphs;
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
        script
    }
}
