//! The configuration file: format, defaults and validation.
//! See `specs/002-bar-with-clock/contracts/config.md` and
//! `specs/003-launcher/contracts/config.md`, `specs/004-taskbar/contracts/config.md`,
//! `specs/005-workspace-taskbars/contracts/config.md` and
//! `specs/006-tooltips/contracts/config.md` and `specs/014-calendar/contracts/config.md`; all
//! keys are in `docs/configuration.md`.

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use serde::Deserialize;
use toml::Spanned;

use crate::calendar::Months;
use crate::locale::Names;
use crate::script;
use crate::sizes::Sizes;
use crate::style::{Background, Color, Paint};
use crate::theme::{self, ColorRef, Fault, Palette, Places, Theme};

mod defaults;
mod tables;
mod types;
mod values;

pub use types::*;

use defaults::{PANEL_POINTS, builtin_backgrounds};
use tables::{File, FileBackground, FileButton, FileButtonMenu, FileLine, FilePaint};
use values::{FontSpec, Glyph};

/// No configuration needs more than this.
const MAX_FILE: u64 = 1 << 20;

/// More further clocks than this do not fit under a month.
const MAX_CLOCKS: usize = 8;

/// What a `command` of the clock says; `None` for a calendar that there is not.
fn clock_click(command: &str) -> Option<ClockClick> {
    Some(match command.trim() {
        "" => ClockClick::Nothing,
        "calendar" => ClockClick::Calendar(Months::One),
        "calendar:3" => ClockClick::Calendar(Months::Three),
        "calendar:12" => ClockClick::Calendar(Months::Twelve),
        other if other.starts_with("calendar:") => return None,
        _ => ClockClick::Run(command.to_owned()),
    })
}

impl FileButton {
    fn resolve(self, palette: &Palette, sizes: Sizes) -> Result<Button, String> {
        let given = |c: Option<String>| c.filter(|c| !c.trim().is_empty());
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
            border_width: self.border_width.map_or(1, |w| w.0),
            normal,
            hover,
            pressed: over("pressed", self.pressed, hover)?,
        })
    }
}
/// A colour that a key gives.
type Named = Option<Spanned<ColorRef>>;
/// A problem in the text of a configuration file.
#[derive(Debug)]
pub struct Invalid(String);

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.trim_end())
    }
}

impl Config {
    /// Parses the text of a file. Errors name the line and key. Themes of files are not found.
    pub fn parse(text: &str) -> Result<Self, Invalid> {
        Self::parse_in(text, None)
    }

    /// [`Self::parse`] with the directory of the theme files.
    pub fn parse_in(text: &str, themes: Option<&Path>) -> Result<Self, Invalid> {
        Self::build(text, themes, None)
    }

    /// The defaults for a bar of `section`, or else of `[panel]`, with the file over them. With
    /// no `section`, also the same for each `[[monitor]]` whose bar is of another size.
    fn build(text: &str, themes: Option<&Path>, section: Option<Sizes>) -> Result<Self, Invalid> {
        let file: File = toml::from_str(text).map_err(|e| Invalid(e.to_string()))?;
        let palette = palette(text, themes, file.theme, file.accent, file.palette)?;
        let thickness = file.panel.size.map(|s| s.0);
        let width = file.panel.width.as_ref().map(|w| w.get_ref().0);
        let general = Sizes {
            size: thickness.or(width).unwrap_or(Sizes::default().size),
            horizontal: file.panel.position.unwrap_or_default().horizontal(),
        };
        let sizes = section.unwrap_or(general);
        let mut config = Self::themed(&palette, sizes);
        if let Some(language) = file.language {
            if !crate::i18n::valid(language.get_ref()) {
                let what = format!(
                    "language: expected a code such as \"de\" or \"pt_BR\", not {:?}",
                    language.get_ref()
                );
                return Err(invalid_at(text, language.span().start, what));
            }
            config.language = language.into_inner();
        }
        let mut backgrounds = builtin_backgrounds(&palette);
        // The colour of a key, which `target` keeps without one.
        let colour = |key: &str, value: Named, target: &mut Color| {
            if let Some(value) = value {
                *target = palette
                    .get(value.get_ref())
                    .map_err(|e| invalid_at(text, value.span().start, format!("{key}: {e}")))?;
            }
            Ok::<_, Invalid>(())
        };
        // The defaults refer to these names, which the file may redefine.
        for (name, background) in file.background {
            let background = background.resolve(|key, value| {
                let mut found = Color::TRANSPARENT;
                colour(&format!("background.{name}.{key}"), value, &mut found)?;
                Ok(found)
            })?;
            backgrounds.insert(name, background);
        }
        config.set_default_backgrounds(&backgrounds);

        let lookup = |key: &str, name: Spanned<String>| {
            if name.get_ref() == "none" {
                return Ok(None);
            }
            backgrounds
                .get(name.get_ref())
                .copied()
                .map(Some)
                .ok_or_else(|| {
                    invalid_at(
                        text,
                        name.span().start,
                        format!("{key}: no background {:?}", name.get_ref()),
                    )
                })
        };

        for (name, button) in file.button {
            let at = button.span().start;
            let button = if valid_name(&name) {
                button.into_inner().resolve(&palette, sizes)
            } else {
                Err("a name is letters, digits, \"-\" and \"_\"".to_owned())
            };
            let button = button.map_err(|e| invalid_at(text, at, format!("button.{name}: {e}")))?;
            config.buttons.insert(name, button);
        }
        for (name, table) in file.script {
            let at = table.span().start;
            let table = table.into_inner();
            let fail = |what: &str| invalid_at(text, at, format!("script.{name}: {what}"));
            if !valid_name(&name) {
                return Err(fail("a name is letters, digits, \"-\" and \"_\""));
            }
            let given = |c: Option<String>| c.filter(|c| !c.trim().is_empty());
            let exec = given(table.exec).ok_or_else(|| fail("expected exec"))?;
            let interval = table.interval.map_or(0, |i| i.0);
            if interval == 0 && table.timeout.is_some() {
                return Err(fail("timeout is for a script with an interval"));
            }
            let font = |given: Option<FontSpec>, points| {
                let points = sizes.points(points);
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
            .map(|(class, role)| (class.to_owned(), palette.role(role)))
            .into();
            for (class, value) in table.states {
                let mut found = Color::TRANSPARENT;
                colour(
                    &format!("script.{name}.states.{class}"),
                    Some(value),
                    &mut found,
                )?;
                states.insert(class, found);
            }
            let mut color = palette.role("text");
            colour(&format!("script.{name}.color"), table.color, &mut color)?;
            let background = match table.background {
                Some(n) => lookup(&format!("script.{name}.background"), n)?,
                None => backgrounds.get("box").copied(),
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
                    glyphs(text, &format!("script.{name}.glyphs"), list)?
                }
                _ => Vec::new(),
            };
            let script = Script {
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
                    .map_or([sizes.length(1); 2], |p| p.map(|p| p.0)),
                font: font(table.font, 9.0),
                color,
                icon,
                icon_size: table.icon_size.map_or_else(|| sizes.icon(20), |v| v.0),
                glyph: table.glyph.map_or_else(String::new, |g| g.0),
                glyphs,
                glyph_font: font(table.glyph_font, 15.0),
                max_lines: table.max_lines.map_or(3, |v| v.0),
                max_length: table.max_length.map_or(40, |v| v.0),
                tooltip: table.tooltip.unwrap_or_default(),
                states,
                failed_color: palette.role("dimmed"),
                command: given(table.command),
                middle_command: given(table.middle_command),
                right_command: given(table.right_command),
                scroll_up_command: given(table.scroll_up_command),
                scroll_down_command: given(table.scroll_down_command),
            };
            config.scripts.insert(name, script);
        }
        // The names of a "button:A,B", each of which must be a button.
        let names = |key: &str, at: usize, list: &str| {
            list.split(',')
                .map(|name| {
                    let name = name.trim();
                    if config.buttons.contains_key(name) {
                        Ok(name.to_owned())
                    } else {
                        let what = format!("{key}: no [button.{name}]");
                        Err(invalid_at(text, at, what))
                    }
                })
                .collect::<Result<Vec<_>, _>>()
        };

        let panel = file.panel;
        if let Some(position) = panel.position {
            config.panel.position = position;
        }
        if let Some(width) = panel.width {
            if panel.size.is_some() {
                let what = "panel.width is the old name of panel.size: set only one".to_owned();
                return Err(invalid_at(text, width.span().start, what));
            }
            config.panel.size = width.into_inner().0;
        }
        if let Some(size) = panel.size {
            config.panel.size = size.0;
        }
        // What an `items` key lists; its boxes of buttons are added to `boxes`.
        let items = |key: &str,
                     listed: Vec<Spanned<String>>,
                     boxes: &mut Vec<Vec<String>>,
                     scripts: &mut Vec<String>| {
            let mut items = Vec::new();
            for item in listed {
                let (at, name) = (item.span().start, item.into_inner());
                let found = if let Some(list) = name.strip_prefix(BUTTON) {
                    boxes.push(names(key, at, list)?);
                    Item::Buttons(boxes.len() - 1)
                } else if let Some(script) = name.strip_prefix(SCRIPT) {
                    if !config.scripts.contains_key(script) {
                        let what = format!("{key}: no [script.{script}]");
                        return Err(invalid_at(text, at, what));
                    }
                    scripts.push(script.to_owned());
                    Item::Script(scripts.len() - 1)
                } else {
                    ITEMS
                        .iter()
                        .find(|i| i.0 == name)
                        .map(|i| i.1)
                        .ok_or_else(|| {
                            let known: Vec<String> =
                                ITEMS.iter().map(|i| format!("`{}`", i.0)).collect();
                            let what = format!(
                                "{key}: unknown item {name:?}, expected one of {}, \
                                 `button:NAME` or `script:NAME`",
                                known.join(", ")
                            );
                            invalid_at(text, at, what)
                        })?
                };
                items.push(found);
            }
            Ok::<_, Invalid>(items)
        };
        let (mut boxes, mut shown) = (Vec::new(), Vec::new());
        if let Some(listed) = panel.items {
            config.panel.items = items("panel.items", listed, &mut boxes, &mut shown)?;
        }
        if let Some(padding) = panel.padding {
            config.panel.padding = padding.map(|p| p.0);
        }
        if let Some(spacing) = panel.spacing {
            config.panel.spacing = spacing.0;
        }
        if let Some(name) = panel.background {
            config.panel.background = lookup("panel.background", name)?;
        }

        if let Some(theme) = panel.icon_theme {
            config.panel.icon_theme = theme;
        }
        colour(
            "panel.symbolic_icon_color",
            panel.symbolic_icon_color,
            &mut config.panel.symbolic_icon_color,
        )?;
        if let Some(asb) = panel.hover_icon_asb {
            config.panel.hover_icon_asb = asb;
        }
        if let Some(asb) = panel.pressed_icon_asb {
            config.panel.pressed_icon_asb = asb;
        }

        // After the general panel, which a section starts from.
        for monitor in file.monitor {
            let at = monitor.span().start;
            let monitor = monitor.into_inner();
            let given = |text: Option<String>| text.filter(|t| !t.is_empty());
            let name = given(monitor.name);
            let description = given(monitor.description);
            if name.is_none() && description.is_none() {
                let what = "monitor: expected a name or a description".to_owned();
                return Err(invalid_at(text, at, what));
            }
            let mut panel = config.panel.clone();
            panel.position = monitor.position.unwrap_or(panel.position);
            panel.size = monitor.size.map_or(panel.size, |s| s.0);
            if let Some(listed) = monitor.items {
                panel.items = items("monitor.items", listed, &mut boxes, &mut shown)?;
            }
            let own = Sizes {
                size: panel.size,
                horizontal: panel.position.horizontal(),
            };
            let shows = monitor.bar.unwrap_or(true);
            let sized = if shows && section.is_none() && own != general {
                let sized = Self::build(text, themes, Some(own))?;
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
        config.button_boxes = boxes;
        config.script_items = shown;

        let battery = file.battery;
        let target = &mut config.battery;
        if let Some(name) = battery.background {
            target.background = lookup("battery.background", name)?;
        }
        if let Some(padding) = battery.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = battery.font {
            font.set(&mut target.font);
        }
        if let Some(icons) = battery.icons {
            if icons.get_ref().is_empty() {
                // The bar's own battery, in every state that the file names no glyph for.
                (target.icons, target.charging_icon, target.plugged_icon) = Default::default();
            } else {
                target.icons = glyphs(text, "battery.icons", icons)?;
            }
        }
        for (value, glyph) in [
            (battery.charging_icon, &mut target.charging_icon),
            (battery.plugged_icon, &mut target.plugged_icon),
        ] {
            if let Some(value) = value {
                *glyph = Some(value.0);
            }
        }
        for (key, value, color) in [
            ("color", battery.color, &mut target.color),
            ("sign_color", battery.sign_color, &mut target.sign_color),
            (
                "warning_color",
                battery.warning_color,
                &mut target.warning_color,
            ),
            (
                "critical_color",
                battery.critical_color,
                &mut target.critical_color,
            ),
        ] {
            colour(&format!("battery.{key}"), value, color)?;
        }
        for (value, percent) in [
            (battery.warning, &mut target.warning),
            (battery.critical, &mut target.critical),
            (battery.low, &mut target.low),
        ] {
            *percent = value.map_or(*percent, |v| v.0);
        }
        target.tooltip = battery.tooltip.unwrap_or(target.tooltip);
        target.orientation = battery.orientation.unwrap_or(target.orientation);
        for (value, command) in [
            (battery.low_command, &mut target.low_command),
            (
                battery.ac_connected_command,
                &mut target.ac_connected_command,
            ),
            (
                battery.ac_disconnected_command,
                &mut target.ac_disconnected_command,
            ),
            (battery.command, &mut target.command),
        ] {
            if let Some(value) = value {
                *command = Some(value).filter(|c| !c.trim().is_empty());
            }
        }

        let volume = file.volume;
        let target = &mut config.volume;
        if let Some(name) = volume.background {
            target.background = lookup("volume.background", name)?;
        }
        if let Some(padding) = volume.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = volume.font {
            if let Some(size) = font.size {
                target.panel_points = size.min(PANEL_POINTS);
            }
            font.set(&mut target.font);
        }
        if let Some(icons) = volume.icons {
            target.icons = glyphs(text, "volume.icons", icons)?;
        }
        for (value, glyph) in [
            (volume.muted_icon, &mut target.muted_icon),
            (volume.bluetooth_icon, &mut target.bluetooth_icon),
        ] {
            if let Some(value) = value {
                *glyph = value.0;
            }
        }
        colour("volume.color", volume.color, &mut target.color)?;
        colour(
            "volume.muted_color",
            volume.muted_color,
            &mut target.muted_color,
        )?;
        target.step = volume.step.map_or(target.step, |v| v.0);
        target.max = volume.max.map_or(target.max, |v| v.0);
        target.tooltip = volume.tooltip.unwrap_or(target.tooltip);
        target.percentage = volume.percentage.unwrap_or(target.percentage);
        if let Some(font) = volume.percentage_font {
            font.set(&mut target.percentage_font);
        }
        if let Some(command) = volume.command {
            target.command = Some(command).filter(|c| !c.trim().is_empty());
        }
        if let Some(command) = volume.mixer_command {
            target.mixer_command = Some(command).filter(|c| !c.trim().is_empty());
        }
        colour(
            "volume.slider_color",
            volume.slider_color,
            &mut target.slider_color,
        )?;
        colour(
            "volume.track_color",
            volume.track_color,
            &mut target.track_color,
        )?;

        let microphone = file.microphone_in_use;
        let target = &mut config.microphone_in_use;
        if let Some(name) = microphone.background {
            target.background = lookup("microphone_in_use.background", name)?;
        }
        if let Some(padding) = microphone.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = microphone.font {
            if let Some(size) = font.size {
                target.panel_points = size.min(PANEL_POINTS);
            }
            font.set(&mut target.font);
        }
        for (value, glyph) in [
            (microphone.icon, &mut target.icon),
            (microphone.muted_icon, &mut target.muted_icon),
        ] {
            if let Some(value) = value {
                *glyph = value.0;
            }
        }
        colour(
            "microphone_in_use.color",
            microphone.color,
            &mut target.color,
        )?;
        colour(
            "microphone_in_use.muted_color",
            microphone.muted_color,
            &mut target.muted_color,
        )?;
        target.tooltip = microphone.tooltip.unwrap_or(target.tooltip);

        let brightness = file.brightness;
        let target = &mut config.brightness;
        if let Some(name) = brightness.background {
            target.background = lookup("brightness.background", name)?;
        }
        if let Some(padding) = brightness.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = brightness.font {
            font.set(&mut target.font);
        }
        if let Some(icons) = brightness.icons {
            target.icons = glyphs(text, "brightness.icons", icons)?;
        }
        colour("brightness.color", brightness.color, &mut target.color)?;
        target.step = brightness.step.map_or(target.step, |v| v.0);
        target.min = brightness.min.map_or(target.min, |v| v.0);
        target.tooltip = brightness.tooltip.unwrap_or(target.tooltip);
        target.percentage = brightness.percentage.unwrap_or(target.percentage);
        if let Some(font) = brightness.percentage_font {
            font.set(&mut target.percentage_font);
        }
        target.device = brightness.device.unwrap_or_default();
        if let Some(command) = brightness.command {
            target.command = Some(command).filter(|c| !c.trim().is_empty());
        }

        let osd = file.osd;
        let target = &mut config.osd;
        target.show = osd.show.unwrap_or_default();
        target.position = osd.position.unwrap_or(target.position);
        target.margin = osd.margin.map_or(target.margin, |v| v.0);
        target.monitor = osd.monitor.unwrap_or_default();
        target.timeout = osd.timeout.map_or(target.timeout, |v| v.0);
        target.size = osd.size.map_or(target.size, |s| s.map(|s| s.0));
        if let Some(font) = osd.font {
            font.set(&mut target.font);
        }
        if let Some(name) = osd.background {
            target.background = lookup("osd.background", name)?;
        }
        for (key, value, color) in [
            ("color", osd.color, &mut target.color),
            ("muted_color", osd.muted_color, &mut target.muted_color),
            ("bar_color", osd.bar_color, &mut target.bar_color),
            ("track_color", osd.track_color, &mut target.track_color),
        ] {
            colour(&format!("osd.{key}"), value, color)?;
        }

        let awake = file.keep_awake;
        let target = &mut config.keep_awake;
        if let Some(name) = awake.background {
            target.background = lookup("keep_awake.background", name)?;
        }
        if let Some(name) = awake.active_background {
            target.active_background = lookup("keep_awake.active_background", name)?;
        }
        if let Some(padding) = awake.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = awake.font {
            font.set(&mut target.font);
        }
        for (value, glyph) in [
            (awake.icon, &mut target.icon),
            (awake.active_icon, &mut target.active_icon),
        ] {
            if let Some(value) = value {
                *glyph = value.0;
            }
        }
        colour("keep_awake.color", awake.color, &mut target.color)?;
        colour(
            "keep_awake.active_color",
            awake.active_color,
            &mut target.active_color,
        )?;
        target.tooltip = awake.tooltip.unwrap_or(target.tooltip);

        let layouts = file.keyboard_layout;
        let target = &mut config.keyboard_layout;
        if let Some(name) = layouts.background {
            target.background = lookup("keyboard_layout.background", name)?;
        }
        if let Some(padding) = layouts.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = layouts.font {
            font.set(&mut target.font);
        }
        colour("keyboard_layout.color", layouts.color, &mut target.color)?;
        target.tooltip = layouts.tooltip.unwrap_or(target.tooltip);
        target.names = layouts
            .names
            .into_iter()
            .map(|(name, short)| (name, short.0))
            .collect();

        let media = file.media;
        let target = &mut config.media;
        if let Some(name) = media.background {
            target.background = lookup("media.background", name)?;
        }
        if let Some(padding) = media.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = media.font {
            font.set(&mut target.font);
        }
        if let Some(font) = media.glyph_font {
            font.set(&mut target.glyph_font);
        }
        colour("media.color", media.color, &mut target.color)?;
        colour(
            "media.paused_color",
            media.paused_color,
            &mut target.paused_color,
        )?;
        for (value, glyph) in [
            (media.playing_icon, &mut target.playing_icon),
            (media.paused_icon, &mut target.paused_icon),
        ] {
            if let Some(value) = value {
                *glyph = value.0;
            }
        }
        target.max_length = media.max_length.map_or(target.max_length, |v| v.0);
        target.tooltip = media.tooltip.unwrap_or(target.tooltip);
        target.exclude = media.exclude;

        let menu = file.menu;
        if let Some(name) = menu.background {
            config.menu.background = lookup("menu.background", name)?;
        }
        if let Some(name) = menu.item_background {
            config.menu.item_background = lookup("menu.item_background", name)?;
        }
        if let Some(padding) = menu.padding {
            config.menu.padding = padding.map(|p| p.0);
        }
        if let Some(font) = menu.font {
            font.set(&mut config.menu.font);
        }
        colour("menu.color", menu.color, &mut config.menu.color)?;
        colour(
            "menu.disabled_color",
            menu.disabled_color,
            &mut config.menu.disabled_color,
        )?;
        if let Some(delay) = menu.submenu_delay {
            config.menu.submenu_delay = delay.0;
        }

        let table = file.app_menu;
        let given = |c: Option<String>| c.filter(|c| !c.trim().is_empty());
        let target = &mut config.app_menu;
        target.width = table.width.map_or(target.width, |w| w.0);
        target.lock_command = given(table.lock_command);
        target.logout_command = given(table.logout_command);
        target.suspend_command = given(table.suspend_command);
        target.restart_command = given(table.restart_command);
        target.shutdown_command = given(table.shutdown_command);

        let table = file.workspaces;
        let target = &mut config.workspaces;
        for (key, name, background) in [
            ("background", table.background, &mut target.background),
            (
                "cell_background",
                table.cell_background,
                &mut target.cell_background,
            ),
            (
                "current_background",
                table.current_background,
                &mut target.current_background,
            ),
        ] {
            if let Some(name) = name {
                *background = lookup(&format!("workspaces.{key}"), name)?;
            }
        }
        if let Some(padding) = table.padding {
            target.padding = padding.map(|p| p.0);
        }
        target.spacing = table.spacing.map_or(target.spacing, |v| v.0);
        if let Some(size) = table.cell_size {
            target.cell_size = size.map(|s| s.0);
        }
        target.rows = table.rows.map_or(target.rows, |v| v.0);
        if let Some(columns) = table.columns {
            let at = columns.span().start;
            target.columns = columns.into_inner().0;
            if target.rows > 0 && target.columns > 0 {
                let what = "workspaces.columns: set rows or columns, not both".to_owned();
                return Err(invalid_at(text, at, what));
            }
        }
        target.label = table.label.unwrap_or(target.label);
        if let Some(font) = table.font {
            font.set(&mut target.font);
        }
        colour("workspaces.color", table.color, &mut target.color)?;
        target.tooltip = table.tooltip.unwrap_or(target.tooltip);
        target.mark_occupied = table.mark_occupied.unwrap_or(target.mark_occupied);
        colour(
            "workspaces.mark_color",
            table.mark_color,
            &mut target.mark_color,
        )?;

        let tray = file.tray;
        if let Some(name) = tray.background {
            config.tray.background = lookup("tray.background", name)?;
        }
        if let Some(name) = tray.icon_background {
            config.tray.icon_background = lookup("tray.icon_background", name)?;
        }
        if let Some(padding) = tray.padding {
            config.tray.padding = padding.map(|p| p.0);
        }
        if let Some(spacing) = tray.spacing {
            config.tray.spacing = spacing.0;
        }
        if let Some(size) = tray.icon_size {
            config.tray.icon_size = size.0;
        }
        if let Some(asb) = tray.icon_asb {
            config.tray.icon_asb = asb;
        }

        let tooltip = file.tooltip;
        if let Some(name) = tooltip.background {
            config.tooltip.background = lookup("tooltip.background", name)?;
        }
        if let Some(padding) = tooltip.padding {
            config.tooltip.padding = padding.map(|p| p.0);
        }
        if let Some(font) = tooltip.font {
            font.set(&mut config.tooltip.font);
        }
        colour("tooltip.color", tooltip.color, &mut config.tooltip.color)?;
        if let Some(delay) = tooltip.show_delay {
            config.tooltip.show_delay = delay.0;
        }
        if let Some(delay) = tooltip.hide_delay {
            config.tooltip.hide_delay = delay.0;
        }

        let taskbar = file.taskbar;
        let target = &mut config.taskbar;
        for (key, name, background) in [
            ("background", taskbar.background, &mut target.background),
            (
                "task_background",
                taskbar.task_background,
                &mut target.task_background,
            ),
            (
                "active_background",
                taskbar.active_background,
                &mut target.active_background,
            ),
            (
                "minimized_background",
                taskbar.minimized_background,
                &mut target.minimized_background,
            ),
            (
                "current_background",
                taskbar.current_background,
                &mut target.current_background,
            ),
        ] {
            if let Some(name) = name {
                *background = lookup(&format!("taskbar.{key}"), name)?;
            }
        }
        if let Some(padding) = taskbar.padding {
            target.padding = padding.map(|p| p.0);
        }
        for (value, number) in [
            (taskbar.spacing.map(|v| v.0), &mut target.spacing),
            (taskbar.task_size.map(|v| v.0), &mut target.task_size),
            (
                taskbar.task_min_size.map(|v| v.0),
                &mut target.task_min_size,
            ),
            (taskbar.task_padding.map(|v| v.0), &mut target.task_padding),
        ] {
            *number = value.unwrap_or(*number);
        }
        for (value, asb) in [
            (taskbar.icon_asb, &mut target.icon_asb),
            (taskbar.active_icon_asb, &mut target.active_icon_asb),
            (taskbar.minimized_icon_asb, &mut target.minimized_icon_asb),
        ] {
            *asb = value.unwrap_or(*asb);
        }
        for (value, action) in [
            (taskbar.mouse_left, &mut target.mouse_left),
            (taskbar.mouse_middle, &mut target.mouse_middle),
            (taskbar.mouse_right, &mut target.mouse_right),
            (taskbar.mouse_scroll_up, &mut target.mouse_scroll_up),
            (taskbar.mouse_scroll_down, &mut target.mouse_scroll_down),
        ] {
            *action = value.unwrap_or(*action);
        }

        let launcher = file.launcher;
        if let Some(apps) = launcher.apps {
            for app in &apps {
                if let Some(list) = app.get_ref().strip_prefix(BUTTON) {
                    names("launcher.apps", app.span().start, list)?;
                }
            }
            config.launcher.apps = apps.into_iter().map(Spanned::into_inner).collect();
        }
        if let Some(size) = launcher.icon_size {
            config.launcher.icon_size = size.0;
        }
        if let Some(name) = launcher.background {
            config.launcher.background = lookup("launcher.background", name)?;
        }
        if let Some(name) = launcher.icon_background {
            config.launcher.icon_background = lookup("launcher.icon_background", name)?;
        }
        if let Some(padding) = launcher.padding {
            config.launcher.padding = padding.map(|p| p.0);
        }
        if let Some(spacing) = launcher.spacing {
            config.launcher.spacing = spacing.0;
        }
        if let Some(asb) = launcher.icon_asb {
            config.launcher.icon_asb = asb;
        }
        if let Some(terminal) = launcher.terminal {
            if terminal.get_ref().first().is_none_or(String::is_empty) {
                let what = "launcher.terminal: expected a program".to_owned();
                return Err(invalid_at(text, terminal.span().start, what));
            }
            config.launcher.terminal = terminal.into_inner();
        }

        let clock = file.clock;
        if let Some(name) = clock.background {
            config.clock.background = lookup("clock.background", name)?;
        }
        if let Some(padding) = clock.padding {
            config.clock.padding = padding.map(|p| p.0);
        }
        if let Some(spacing) = clock.spacing {
            config.clock.spacing = spacing.0;
        }
        colour("clock.color", clock.color, &mut config.clock.color)?;
        for (key, command, target) in [
            ("command", clock.command, &mut config.clock.command),
            (
                "middle_command",
                clock.middle_command,
                &mut config.clock.middle_command,
            ),
            (
                "right_command",
                clock.right_command,
                &mut config.clock.right_command,
            ),
        ] {
            let Some(command) = command else {
                continue;
            };
            *target = clock_click(command.get_ref()).ok_or_else(|| {
                let what = format!(
                    "clock.{key}: expected \"calendar\", \"calendar:3\", \"calendar:12\", \
                     \"\" or a command"
                );
                invalid_at(text, command.span().start, what)
            })?;
        }
        let common = zone(text, "clock.timezone", clock.timezone, &None)?;
        config.clock.tooltip_zone = zone(
            text,
            "clock.tooltip_timezone",
            clock.tooltip_timezone,
            &common,
        )?;
        config.clock.names = locale_names(text, "clock.locale", clock.locale)?;
        let clock_config = &mut config.clock;
        for line in clock_config
            .lines
            .iter_mut()
            .chain(&mut clock_config.horizontal_lines)
        {
            line.zone = common.clone();
        }
        if let Some(format) = clock.tooltip {
            config.clock.tooltip = format.0;
        }
        if let Some(lines) = clock.lines {
            let built_in = &config.clock.lines;
            config.clock.lines = clock_lines(text, "clock.lines", lines, built_in, &common)?;
        }
        if let Some(lines) = clock.horizontal_lines {
            let built_in = &config.clock.horizontal_lines;
            config.clock.horizontal_lines =
                clock_lines(text, "clock.horizontal_lines", lines, built_in, &common)?;
        }

        let file = file.calendar;
        let calendar = &mut config.calendar;
        calendar.zone = zone(text, "calendar.timezone", file.timezone, &common)?;
        calendar.names = match locale_names(text, "calendar.locale", file.locale)? {
            Some(names) => Some(names),
            None => config.clock.names.clone(),
        };
        for (value, field, key) in [
            (file.background, &mut calendar.background, "background"),
            (
                file.header_background,
                &mut calendar.header_background,
                "header_background",
            ),
            (
                file.label_background,
                &mut calendar.label_background,
                "label_background",
            ),
            (
                file.today_background,
                &mut calendar.today_background,
                "today_background",
            ),
            (
                file.hover_background,
                &mut calendar.hover_background,
                "hover_background",
            ),
        ] {
            if let Some(name) = value {
                *field = lookup(&format!("calendar.{key}"), name)?;
            }
        }
        for (value, field) in [
            (file.font, &mut calendar.font),
            (file.header_font, &mut calendar.header_font),
            (file.weekday_font, &mut calendar.weekday_font),
        ] {
            if let Some(font) = value {
                font.set(field);
            }
        }
        for (key, value, field) in [
            ("color", file.color, &mut calendar.color),
            (
                "dimmed_color",
                file.dimmed_color,
                &mut calendar.dimmed_color,
            ),
            (
                "weekend_color",
                file.weekend_color,
                &mut calendar.weekend_color,
            ),
            ("week_color", file.week_color, &mut calendar.week_color),
            ("grid_color", file.grid_color, &mut calendar.grid_color),
        ] {
            colour(&format!("calendar.{key}"), value, field)?;
        }
        if let Some(padding) = file.padding {
            calendar.padding = padding.map(|p| p.0);
        }
        if let Some(weekend) = file.weekend {
            calendar.weekend = weekend.into_iter().map(Weekday::from).collect();
        }
        if let Some(grid) = file.grid {
            calendar.grid = grid;
        }
        if let Some(numbers) = file.week_numbers {
            calendar.week_numbers = numbers.into();
        }
        if let Some(first) = file.first_weekday {
            calendar.first_weekday = first.into();
        }
        if let Some(weekdays) = file.weekdays {
            calendar.weekdays = weekdays;
        }
        if let Some(format) = file.date_format {
            calendar.date_format = format.0;
        }
        if let Some(clocks) = file.clocks {
            if clocks.get_ref().len() > MAX_CLOCKS {
                let what = format!("calendar.clocks: expected at most {MAX_CLOCKS} clocks");
                return Err(invalid_at(text, clocks.span().start, what));
            }
            calendar.clocks = clocks
                .into_inner()
                .into_iter()
                .map(|clock| {
                    let inherited = calendar.zone.clone();
                    Ok(WorldClock {
                        label: clock.label,
                        zone: zone(text, "calendar.clocks.timezone", clock.timezone, &inherited)?,
                        format: clock.format.map_or_else(|| "%H:%M".to_owned(), |f| f.0),
                    })
                })
                .collect::<Result<_, Invalid>>()?;
        }
        Ok(config)
    }

    /// The theme file that the configuration file at `path` names, also if it is not there or
    /// the rest of either is wrong: what else to watch.
    pub fn theme_file(path: &Path) -> Option<PathBuf> {
        #[derive(Deserialize)]
        struct Named {
            theme: Option<String>,
        }
        let name = toml::from_str::<Named>(&read(path).ok()?).ok()?.theme?;
        (!theme::is_built_in(&name) && theme_name(&name))
            .then(|| themes_beside(path).join(format!("{name}.toml")))
    }

    /// The file that [`Self::load`] reads.
    pub fn file(explicit: Option<&Path>) -> Option<PathBuf> {
        explicit.map(Path::to_owned).or_else(default_path)
    }

    /// Loads `explicit`, or else the default file if there is one.
    pub fn load(explicit: Option<&Path>) -> Result<Self, String> {
        let (path, required) = match explicit {
            Some(path) => (path.to_owned(), true),
            None => match default_path() {
                Some(path) => (path, false),
                None => return Ok(Self::default()),
            },
        };
        let report = |e: &dyn fmt::Display| format!("{}: {e}", path.display());
        match read(&path) {
            Ok(text) => Self::parse_in(&text, Some(&themes_beside(&path))).map_err(|e| report(&e)),
            Err(e) if !required && e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(report(&e)),
        }
    }
}

/// A theme file has no use for more.
const MAX_THEME: u64 = 64 << 10;

/// Where the theme files of the configuration file at `path` are.
fn themes_beside(path: &Path) -> PathBuf {
    path.parent().unwrap_or(Path::new("")).join("themes")
}

/// Whether a theme may be called this: it becomes the name of a file.
fn theme_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The message for what is wrong with `text`, which has the `[palette]` or is a theme file.
fn theme_fault(text: &str, fault: Fault) -> Invalid {
    match fault {
        Fault::Form(e) => Invalid(e.to_string()),
        Fault::At(at, what) => invalid_at(text, at, what),
    }
}

/// The theme of the file `path`, and where its entries are.
fn theme_from(path: &Path) -> Result<(Theme, String, Places), Invalid> {
    let in_file = |e: &dyn fmt::Display| Invalid(format!("theme {}: {e}", path.display()));
    let data = crate::file::read(path, MAX_THEME).map_err(|e| in_file(&e))?;
    let text = String::from_utf8(data).map_err(|e| in_file(&e))?;
    let base = |name: Option<&str>| theme::built_in(name.unwrap_or("default"));
    let (theme, at) = theme::from_file(&text, base).map_err(|e| in_file(&theme_fault(&text, e)))?;
    Ok((theme, text, at))
}

/// The colours that `theme`, `accent` and `[palette]` of a configuration ask for.
fn palette(
    text: &str,
    themes: Option<&Path>,
    name: Option<Spanned<String>>,
    accent: Option<Spanned<ColorRef>>,
    own: BTreeMap<String, Spanned<ColorRef>>,
) -> Result<Palette, Invalid> {
    // The file of the theme, its text and where its entries are.
    let mut file = None;
    let mut theme = match &name {
        None => theme::built_in("default").unwrap_or_default(),
        Some(name) => {
            let wanted = name.get_ref();
            match theme::built_in(wanted) {
                Some(theme) => theme,
                None => {
                    let unknown = |why: String| {
                        let what = format!("theme: unknown theme {wanted:?}{why}");
                        invalid_at(text, name.span().start, what)
                    };
                    if !theme_name(wanted) {
                        return Err(unknown(String::new()));
                    }
                    let path = themes.map(|dir| dir.join(format!("{wanted}.toml")));
                    let Some(path) = path.filter(|p| p.exists()) else {
                        let names: Vec<&str> = theme::BUILT_IN.iter().map(|t| t.0).collect();
                        let built_in = names.join(", ");
                        let why = format!(": built in are {built_in}; or themes/{wanted}.toml");
                        return Err(unknown(why));
                    };
                    let (theme, own_text, at) = theme_from(&path)?;
                    file = Some((path, own_text, at));
                    theme
                }
            }
        }
    };
    let at = theme::extend(&mut theme, accent, own).map_err(|e| theme_fault(text, e))?;
    Palette::new(&theme).map_err(|e| {
        let key = |prefix: &str| match prefix {
            "accent" => "accent".to_owned(),
            _ => format!("palette.{}", e.name),
        };
        if let Some((start, prefix)) = at.get(&e.name) {
            return invalid_at(text, *start, format!("{}: {}", key(prefix), e.what));
        }
        match &file {
            Some((path, own_text, at)) => {
                let (start, prefix) = at.get(&e.name).copied().unwrap_or((0, "palette."));
                let found = invalid_at(own_text, start, format!("{}: {}", key(prefix), e.what));
                Invalid(format!("theme {}: {found}", path.display()))
            }
            None => Invalid(format!("palette.{}: {}", e.name, e.what)),
        }
    })
}

/// Whether a button or a script may be called this.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The lines of a clock that the key `key` lists.
fn clock_lines(
    text: &str,
    key: &str,
    lines: Spanned<Vec<FileLine>>,
    built_in: &[Line],
    common: &Option<TimeZone>,
) -> Result<Vec<Line>, Invalid> {
    if !(1..=4).contains(&lines.get_ref().len()) {
        let what = format!("{key}: expected 1 to 4 lines");
        return Err(invalid_at(text, lines.span().start, what));
    }
    let zone_key = format!("{key}.timezone");
    lines
        .into_inner()
        .into_iter()
        .enumerate()
        .map(|(n, line)| {
            // Without a size, that of the built-in line at its place, or of the last one.
            let size = built_in[n.min(built_in.len() - 1)].font.size;
            Ok(Line {
                format: line.format.0,
                fit: line.font.size.is_none(),
                font: line.font.or_points(size),
                zone: zone(text, &zone_key, line.timezone, common)?,
            })
        })
        .collect()
}

/// The zone that `name` asks for: `""` or no key the `inherited` one, `"local"` the system's,
/// which is `None`, and else a zone of the tz database.
fn zone(
    text: &str,
    key: &str,
    name: Option<Spanned<String>>,
    inherited: &Option<TimeZone>,
) -> Result<Option<TimeZone>, Invalid> {
    let Some(name) = name.filter(|name| !name.get_ref().is_empty()) else {
        return Ok(inherited.clone());
    };
    if name.get_ref() == "local" {
        return Ok(None);
    }
    TimeZone::get(name.get_ref()).map(Some).map_err(|_| {
        let what = format!("{key}: unknown time zone {:?}", name.get_ref());
        invalid_at(text, name.span().start, what)
    })
}

/// The names of the locale that `name` asks for; `None` for `""` and no key.
fn locale_names(
    text: &str,
    key: &str,
    name: Option<Spanned<String>>,
) -> Result<Option<Box<Names>>, Invalid> {
    let Some(name) = name.filter(|name| !name.get_ref().is_empty()) else {
        return Ok(None);
    };
    match Names::find(name.get_ref()) {
        Some(names) => Ok(Some(Box::new(names))),
        None => {
            let what = format!("{key}: unknown locale {:?}", name.get_ref());
            Err(invalid_at(text, name.span().start, what))
        }
    }
}

/// The glyphs of a level.
fn glyphs(text: &str, key: &str, icons: Spanned<Vec<Glyph>>) -> Result<Vec<String>, Invalid> {
    if !(1..=101).contains(&icons.get_ref().len()) {
        let what = format!("{key}: expected 1 to 101 glyphs");
        return Err(invalid_at(text, icons.span().start, what));
    }
    Ok(icons.into_inner().into_iter().map(|g| g.0).collect())
}

fn invalid_at(text: &str, offset: usize, what: String) -> Invalid {
    let line = 1 + text[..offset.min(text.len())].matches('\n').count();
    Invalid(format!("line {line}: {what}"))
}

fn read(path: &Path) -> io::Result<String> {
    String::from_utf8(crate::file::read(path, MAX_FILE)?)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// `$XDG_CONFIG_HOME/specbar/config.toml`, or `~/.config/specbar/config.toml`.
fn default_path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".config")))?;
    Some(dir.join("specbar/config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asb::Asb;

    fn error(text: &str) -> String {
        Config::parse(text).unwrap_err().to_string()
    }

    #[test]
    fn the_display_is_off_unless_a_change_is_named() {
        let config = Config::default();
        assert!(config.osd.show.is_empty());
        assert!(!config.osd_shows(OsdShow::Volume));
        let config = Config::parse(
            "[osd]\nshow = [\"brightness\", \"volume\"]\nposition = \"centre\"\nbar_color = \"good\"",
        )
        .unwrap();
        assert!(config.osd_shows(OsdShow::Volume) && config.osd_shows(OsdShow::Brightness));
        assert!(!config.osd_shows(OsdShow::Microphone));
        assert_eq!(config.osd.position, OsdPosition::Center);
        assert_eq!(config.osd.bar_color, Palette::default().role("good"));
        for wrong in [
            "show = [\"battery\"]",
            "timeout = 0",
            "size = [10, 10]",
            "position = \"middle\"",
            "background = \"nothing\"",
        ] {
            assert!(
                Config::parse(&format!("[osd]\n{wrong}")).is_err(),
                "{wrong}"
            );
        }
        // A monitor's section has none of its own.
        let section = "[[monitor]]\nname = \"a\"\n[monitor.osd]\nshow = []";
        assert!(Config::parse(section).is_err());
    }

    #[test]
    fn every_default_follows_a_redefined_background() {
        // Of each name, the parts that have it by default: all of them change, and no other.
        let parts = |config: &Config| {
            let text = format!("{config:?}");
            text.matches("border_width: 77").count()
        };
        let mut total = 0;
        for name in builtin_backgrounds(&Palette::default()).keys() {
            let file = format!("[background.{name}]\nborder_width = 77\n");
            let found = parts(&Config::parse(&file).unwrap());
            assert!(found > 0, "nothing has the background {name}");
            total += found;
        }
        let all = format!("{:?}", Config::default());
        assert_eq!(total, all.matches("border_width: ").count());

        let file = "[background.cell]\nborder_width = 77\n";
        let cell = Config::parse(file).unwrap().workspaces.cell_background;
        assert_eq!(cell.unwrap().border_width, 77);
    }

    #[test]
    fn a_palette_name_colours_everything_that_uses_it() {
        let config = Config::parse("[palette]\ntext = \"#102030 90\"").unwrap();
        let text = Color::rgb(0x102030, 90);
        assert_eq!(config.clock.color, text);
        assert_eq!(config.tooltip.color, text);
        assert_eq!(config.menu.color, text);
        assert_eq!(config.panel.symbolic_icon_color, text);
        // Dimmer ones are the same colour, more transparent.
        assert_eq!(config.menu.disabled_color, Color::rgb(0x102030, 35));
        assert_eq!(config.volume.muted_color, Color::rgb(0x102030, 40));
    }

    #[test]
    fn names_work_wherever_colours_do() {
        let config = Config::parse(
            "[palette]\nmine = \"#010203 50\"\n\
             [clock]\ncolor = \"mine\"\n\
             [background.box]\nfill = \"mine 20\"\nhover = { border = \"mine\" }\n\
             [button.b]\nglyph = \"g\"\ncolor = \"mine\"\ncommand = \"c\"",
        )
        .unwrap();
        assert_eq!(config.clock.color, Color::rgb(0x010203, 50));
        let background = config.clock.background.unwrap();
        assert_eq!(background.normal.fill, Color::rgb(0x010203, 20));
        assert_eq!(background.hover.border, Color::rgb(0x010203, 50));
        let ButtonFace::Glyph { color, .. } = &config.buttons["b"].face else {
            panic!("no glyph");
        };
        assert_eq!(*color, Color::rgb(0x010203, 50));
    }

    #[test]
    fn single_keys_win_over_the_palette_and_that_over_the_theme() {
        let config = Config::parse(
            "theme = \"catppuccin-frappe\"\n[palette]\ntext = \"#111111\"\n\
             [clock]\ncolor = \"#222222\"",
        )
        .unwrap();
        assert_eq!(config.clock.color, Color::rgb(0x222222, 100));
        assert_eq!(config.tooltip.color, Color::rgb(0x111111, 100));
        // From the theme: Frappé's red.
        assert_eq!(config.calendar.weekend_color, Color::rgb(0xe78284, 100));
        assert_eq!(config.battery.critical_color, Color::rgb(0xe78284, 100));
    }

    #[test]
    fn the_accent_of_a_theme_can_be_chosen() {
        let today = |text: &str| {
            let config = Config::parse(text).unwrap();
            config.calendar.today_background.unwrap().normal.border
        };
        let frappe = "theme = \"catppuccin-frappe\"\n";
        assert_eq!(today(frappe), Color::rgb(0xca9ee6, 100));
        let blue = format!("{frappe}accent = \"blue\"");
        assert_eq!(today(&blue), Color::rgb(0x8caaee, 100));
        // The palette wins over the key.
        let own = format!("{blue}\n[palette]\naccent = \"#010101\"");
        assert_eq!(today(&own), Color::rgb(0x010101, 100));
        // The default theme has the fill in its accent.
        let config = Config::parse("accent = \"#020202\"").unwrap();
        let fill = config.taskbar.active_background.unwrap().normal.fill;
        assert_eq!(fill, Color::rgb(0x020202, 50));
    }

    #[test]
    fn a_light_theme_darkens_hovered_icons() {
        let light = Config::parse("theme = \"catppuccin-latte\"").unwrap();
        assert_eq!(light.panel.hover_icon_asb, Asb::new(100, 0, -10));
        assert_eq!(light.panel.pressed_icon_asb, Asb::new(100, 0, -25));
        let set = "theme = \"catppuccin-latte\"\n[panel]\nhover_icon_asb = [100, 0, 5]";
        let set = Config::parse(set).unwrap();
        assert_eq!(set.panel.hover_icon_asb, Asb::new(100, 0, 5));
    }

    #[test]
    fn unknown_names_of_colours_and_themes_are_errors_that_name_the_key() {
        for (text, expected) in [
            (
                "[clock]\ncolor = \"nope\"",
                "line 2: clock.color: unknown colour \"nope\"",
            ),
            (
                "[palette]\na = \"nope\"",
                "line 2: palette.a: unknown colour \"nope\"",
            ),
            (
                "accent = \"nope\"",
                "line 1: accent: unknown colour \"nope\"",
            ),
            (
                "accent = \"mauve\"",
                "line 1: accent: unknown colour \"mauve\"",
            ),
            ("[palette]\nA = \"#000000\"", "line 2: palette.A: a name is"),
            ("[palette]\na = \"a\"", "line 2: palette.a: the names refer"),
            (
                "[background.x]\nfill = \"nope\"",
                "line 2: background.x.fill: unknown",
            ),
            (
                "[background.x.pressed]\nborder = \"nope\"",
                "line 2: background.x.pressed.border: unknown",
            ),
            (
                "theme = \"frappe\"",
                "line 1: theme: unknown theme \"frappe\": built in are",
            ),
            ("theme = \"../x\"", "line 1: theme: unknown theme \"../x\""),
        ] {
            let got = error(text);
            assert!(got.contains(expected), "{text:?}: {got}");
        }
    }

    #[test]
    fn a_theme_file_beside_the_configuration_is_a_theme() {
        let dir = std::env::temp_dir().join(format!("specbar-theme-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        let theme = dir.join("themes/mine.toml");
        let config = "theme = \"mine\"";
        let load = || Config::parse_in(config, Some(&dir.join("themes")));
        let write = |text: &str| std::fs::write(&theme, text).unwrap();

        write("base = \"catppuccin-mocha\"\naccent = \"teal\"\n[palette]\ntext = \"sky\"");
        let loaded = load().unwrap();
        assert_eq!(loaded.clock.color, Color::rgb(0x89dceb, 100));
        let today = loaded.calendar.today_background.unwrap();
        assert_eq!(today.normal.border, Color::rgb(0x94e2d5, 100));
        // Without a base it starts from the default theme.
        write("[palette]\ntext = \"#030303\"");
        assert_eq!(load().unwrap().volume.color, Color::rgb(0x030303, 100));

        // It has colours and nothing else: no commands, above all.
        for (text, expected) in [
            ("[clock]\ncommand = \"x\"", "unknown field `clock`"),
            ("command = \"x\"", "unknown field `command`"),
            (
                "base = \"mine\"",
                "line 1: base: no built-in theme \"mine\"",
            ),
            (
                "[palette]\n\ntext = \"no\"",
                "line 3: palette.text: unknown colour",
            ),
            ("[palette]\ntext = 1", "invalid type"),
        ] {
            write(text);
            let got = load().unwrap_err().to_string();
            assert!(got.contains("themes/mine.toml"), "{got}");
            assert!(got.contains(expected), "{text:?}: {got}");
        }
        write(&format!("# {}", "x".repeat(70_000)));
        assert!(load().unwrap_err().to_string().contains("larger than"));
        let many: String = (0..300).map(|n| format!("c{n} = \"#000000\"\n")).collect();
        write(&format!("[palette]\n{many}"));
        assert!(load().unwrap_err().to_string().contains("more than 256"));

        // What to watch is known also while the theme is wrong or missing.
        let file = dir.join("config.toml");
        std::fs::write(&file, config).unwrap();
        assert_eq!(Config::theme_file(&file), Some(theme.clone()));
        assert!(Config::load(Some(&file)).is_err());
        std::fs::remove_file(&theme).unwrap();
        assert_eq!(Config::theme_file(&file), Some(theme));
        assert!(Config::load(Some(&file)).is_err());
        std::fs::write(&file, "theme = \"catppuccin-latte\"").unwrap();
        assert_eq!(Config::theme_file(&file), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A directory with `themes/mine.toml`, which `theme = "mine"` reads.
    fn with_theme(label: &str) -> (PathBuf, impl Fn(&str) -> Result<Config, Invalid>) {
        let name = format!("specbar-{label}-{}", std::process::id());
        let themes = std::env::temp_dir().join(name).join("themes");
        std::fs::create_dir_all(&themes).unwrap();
        let dir = themes.parent().unwrap().to_owned();
        let load = move |theme: &str| {
            std::fs::write(themes.join("mine.toml"), theme).unwrap();
            Config::parse_in("theme = \"mine\"", Some(&themes))
        };
        (dir, load)
    }

    #[test]
    fn a_copy_of_a_built_in_theme_file_is_the_same_theme() {
        let (dir, load) = with_theme("copy");
        for (name, text) in theme::BUILT_IN {
            let built_in = Config::parse(&format!("theme = \"{name}\"")).unwrap();
            assert!(load(text).unwrap() == built_in, "{name}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_theme_file_says_whether_it_is_light_or_takes_that_from_its_base() {
        let (dir, load) = with_theme("light");
        let darkens = |theme: &str| {
            let hover = load(theme).unwrap().panel.hover_icon_asb;
            assert!(hover == Asb::new(100, 0, -10) || hover == Asb::new(100, 0, 10));
            hover == Asb::new(100, 0, -10)
        };
        assert!(!darkens(""));
        assert!(darkens("light = true"));
        assert!(darkens("base = \"catppuccin-latte\""));
        assert!(!darkens("base = \"catppuccin-latte\"\nlight = false"));
        assert!(darkens("base = \"catppuccin-mocha\"\nlight = true"));

        let got = load("# mine\nlight = \"yes\"").unwrap_err().to_string();
        for expected in ["themes/mine.toml", "line 2", "light", "expected a boolean"] {
            assert!(got.contains(expected), "{expected:?}: {got}");
        }
        // Not a key of the configuration.
        assert!(error("light = true").contains("unknown field `light`"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_monitor_section_starts_from_the_general_panel() {
        let config = Config::parse(
            r#"
            [panel]
            position = "top"
            items = ["clock", "button:a"]
            spacing = 7
            [button.a]
            glyph = "a"
            command = "true"
            [[monitor]]
            name = "DP-1"
            size = 30
            items = ["button:a", "taskbar"]
            [[monitor]]
            description = "Dell U2720Q"
            position = "left"
            [[monitor]]
            name = "HDMI-A-1"
            description = "Acme"
            bar = false
            "#,
        )
        .unwrap();
        assert_eq!(config.monitor_for("DP-1", "Dell U2720Q X (DP-1)"), Some(0));
        assert_eq!(config.monitor_for("DP-2", "Dell U2720Q X (DP-2)"), Some(1));
        assert_eq!(config.monitor_for("HDMI-A-1", "Acme 1"), Some(2));
        assert_eq!(config.monitor_for("HDMI-A-1", "Other"), None);
        assert_eq!(config.monitor_for("DP-3", ""), None);

        let first = config.monitors[0].panel.as_ref().unwrap();
        assert_eq!((first.position, first.size), (Edge::Top, 30));
        assert_eq!(first.items, [Item::Buttons(1), Item::Taskbar]);
        assert_eq!(first.spacing, 7);
        let second = config.monitors[1].panel.as_ref().unwrap();
        assert_eq!((second.position, second.size), (Edge::Left, 42));
        assert_eq!(second.items, config.panel.items);
        assert_eq!(config.monitors[2].panel, None);
        assert_eq!(config.button_boxes, [["a"], ["a"]]);
        assert!(config.shows(Item::Taskbar));
        assert!(!config.shows(Item::Tray));
        assert_eq!(&config.for_monitor(0).panel, first);
    }

    #[test]
    fn a_monitor_section_needs_a_monitor_and_known_items() {
        let what = error("[[monitor]]\nname = \"\"\nsize = 3");
        assert!(what.contains("expected a name or a description"), "{what}");
        let what = error("[[monitor]]\nname = \"a\"\nitems = [\"nope\"]");
        assert!(
            what.contains("line 3: monitor.items: unknown item"),
            "{what}"
        );
    }

    #[test]
    fn the_clock_opens_the_calendar_unless_told_otherwise() {
        use ClockClick::{Calendar, Nothing, Run};
        use Months::{One, Three, Twelve};
        let clicks = |text: &str| {
            let clock = Config::parse(text).unwrap().clock;
            [clock.command, clock.middle_command, clock.right_command]
        };
        let built_in = [Calendar(One), Calendar(Three), Calendar(Twelve)];
        assert_eq!(clicks(""), built_in);
        let given = "[clock]\ncommand = \"calendar:12\"\nmiddle_command = \"calendar\"\n\
                     right_command = \" calendar:3 \"";
        assert_eq!(
            clicks(given),
            [Calendar(Twelve), Calendar(One), Calendar(Three)]
        );
        let none = "[clock]\ncommand = \"\"\nmiddle_command = \"\"\nright_command = \" \"";
        assert_eq!(clicks(none), [Nothing, Nothing, Nothing]);
        // A command of one's own leaves the other buttons as they are.
        let own = [
            Run("gsimplecal".to_owned()),
            Calendar(Three),
            Calendar(Twelve),
        ];
        assert_eq!(clicks("[clock]\ncommand = \"gsimplecal\""), own);
        assert_eq!(
            clicks("[clock]\nright_command = \"calendar -y\"")[2],
            Run("calendar -y".to_owned())
        );
        for key in ["command", "middle_command", "right_command"] {
            for value in ["calendar:1", "calendar:6", "calendar:", "calendar:year"] {
                let what = error(&format!("[clock]\n{key} = \"{value}\""));
                let expected = format!("line 2: clock.{key}: expected \"calendar\"");
                assert!(what.contains(&expected), "{value}: {what}");
            }
        }
    }

    #[test]
    fn the_indicator_takes_rows_or_columns() {
        let config = Config::parse(
            "[panel]\nitems = [\"workspaces\"]\n[workspaces]\nrows = 2\nlabel = \"name\"\n\
             cell_size = [30, 12]\nmark_occupied = true\n",
        )
        .unwrap();
        assert_eq!(config.panel.items, [Item::Workspaces]);
        let table = config.workspaces;
        assert_eq!((table.rows, table.columns), (2, 0));
        assert_eq!((table.label, table.cell_size), (Label::Name, [30, 12]));
        assert!(table.mark_occupied);
        assert!(!Config::default().panel.items.contains(&Item::Workspaces));
        for (text, key) in [
            ("rows = 2\ncolumns = 2", "workspaces.columns"),
            ("rows = -1", "rows = -1"),
            ("columns = 65", "columns = 65"),
            ("cell_size = [0, 5]", "cell_size"),
            ("label = \"roman\"", "label"),
            (
                "current_background = \"no\"",
                "workspaces.current_background",
            ),
        ] {
            let error = Config::parse(&format!("[workspaces]\n{text}\n")).unwrap_err();
            assert!(error.to_string().contains(key), "{text}: {error}");
        }
    }

    #[test]
    fn zones_are_inherited_and_local_is_the_systems() {
        let config = Config::parse(
            "[clock]\ntimezone = \"America/New_York\"\ntooltip_timezone = \"local\"\n\
             lines = [{ format = \"%H\", font = \"a 8\" }, \
             { format = \"%H\", font = \"a 8\", timezone = \"Asia/Tokyo\" }]\n\
             [[calendar.clocks]]\nlabel = \"here\"\ntimezone = \"local\"\n\
             [[calendar.clocks]]\n",
        )
        .unwrap();
        let zone = |name| Some(TimeZone::get(name).unwrap());
        let new_york = zone("America/New_York");
        assert_eq!(config.clock.lines[0].zone, new_york);
        assert_eq!(config.clock.lines[1].zone, zone("Asia/Tokyo"));
        assert_eq!(config.clock.tooltip_zone, None);
        assert_eq!(config.calendar.zone, new_york);
        assert_eq!(config.calendar.clocks[0].zone, None);
        assert_eq!(config.calendar.clocks[1].zone, new_york);
        assert_eq!(config.calendar.clocks[1].format, "%H:%M");

        // Also the built-in lines.
        let config = Config::parse("[clock]\ntimezone = \"Asia/Tokyo\"").unwrap();
        assert!(
            config
                .clock
                .lines
                .iter()
                .all(|l| l.zone == zone("Asia/Tokyo"))
        );
        assert_eq!(config.clock.tooltip_zone, zone("Asia/Tokyo"));
        let config = Config::parse("[calendar]\ntimezone = \"Asia/Tokyo\"").unwrap();
        assert_eq!(config.clock.lines[0].zone, None);
        assert_eq!(config.calendar.zone, zone("Asia/Tokyo"));
    }

    #[test]
    fn the_calendar_takes_the_clocks_locale_unless_it_has_one() {
        let de = Names::find("de_DE").map(Box::new);
        let config = Config::parse("[clock]\nlocale = \"de_DE\"").unwrap();
        assert_eq!(
            (config.clock.names, config.calendar.names),
            (de.clone(), de.clone())
        );
        let config = Config::parse("[calendar]\nlocale = \"de_DE.UTF-8\"").unwrap();
        assert_eq!((config.clock.names, config.calendar.names), (None, de));
    }

    #[test]
    fn unknown_zones_and_locales_name_the_key() {
        for (text, key) in [
            ("[clock]\ntimezone = \"Mars/Base\"", "clock.timezone"),
            (
                "[clock]\ntooltip_timezone = \"x\"",
                "clock.tooltip_timezone",
            ),
            (
                "[clock]\nlines = [{ format = \"%H\", font = \"a 8\", timezone = \"x\" }]",
                "clock.lines.timezone",
            ),
            ("[calendar]\ntimezone = \"x\"", "calendar.timezone"),
            (
                "[[calendar.clocks]]\ntimezone = \"x\"",
                "calendar.clocks.timezone",
            ),
            ("[clock]\nlocale = \"xx_XX\"", "clock.locale"),
            ("[calendar]\nlocale = \"german\"", "calendar.locale"),
            ("[calendar]\nfirst_weekday = \"Montag\"", "first_weekday"),
            ("[calendar]\nweek_numbers = \"jp\"", "week_numbers"),
            ("[calendar]\ndate_format = \"%!\"", "date_format"),
            (
                "[calendar]\ntoday_background = \"nope\"",
                "calendar.today_background",
            ),
        ] {
            let error = error(text);
            assert!(
                error.contains(key) && error.contains("line "),
                "{text}: {error}"
            );
        }
        let many = "[[calendar.clocks]]\n".repeat(MAX_CLOCKS + 1);
        assert!(error(&many).contains("calendar.clocks"));
    }

    #[test]
    fn an_empty_file_is_the_default() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
    }

    #[test]
    fn keys_override_the_defaults_one_by_one() {
        let config = Config::parse(
            "[panel]\nwidth = 50\nitems = [\"clock\"]\n[clock]\npadding = [3, 4]\ncommand = \"\"\n",
        )
        .unwrap();
        assert_eq!(config.panel.size, 50);
        assert_eq!(config.panel.items, [Item::Clock]);
        assert_eq!(config.panel.spacing, 2);
        assert_eq!(config.clock.padding, [3, 4]);
        assert_eq!(config.clock.command, ClockClick::Nothing);
        // What is not set follows the size.
        assert_eq!(config.clock.lines[0].font.size, 9.5);
    }

    #[test]
    fn what_is_not_set_follows_the_size() {
        let file = "[panel]\nsize = 84\n[button.b]\nglyph = \"g\"\ncommand = \"c\"\n\
                    [script.s]\nexec = \"c\"\n";
        let config = Config::parse(file).unwrap();
        assert_eq!(config.panel.spacing, 4);
        assert_eq!(config.launcher.icon_size, 48);
        assert_eq!(config.launcher.padding, [10, 10]);
        assert_eq!(config.tray.icon_size, 48);
        assert_eq!(config.taskbar.task_size, 68);
        assert_eq!(config.taskbar.task_min_size, 36);
        assert_eq!(config.taskbar.task_padding, 8);
        assert_eq!(config.clock.padding, [2, 2]);
        assert_eq!(config.clock.lines[0].font.size, 16.0);
        assert_eq!(config.clock.horizontal_lines[0].font.size, 18.0);
        assert_eq!(config.battery.font.size, 30.0);
        assert_eq!(config.volume.font.size, 40.0);
        assert_eq!(config.volume.percentage_font.size, 16.0);
        assert_eq!(config.workspaces.cell_size, [48, 40]);
        assert_eq!(config.media.glyph_font.size, 30.0);
        let script = &config.scripts["s"];
        assert_eq!((script.icon_size, script.padding), (40, [2, 2]));
        assert_eq!((script.font.size, script.glyph_font.size), (18.0, 30.0));
        let ButtonFace::Glyph { font, .. } = &config.buttons["b"].face else {
            panic!("a glyph");
        };
        assert_eq!(font.size, 40.0);
        // Popups and borders do not.
        let default = Config::default();
        assert_eq!(config.menu, default.menu);
        assert_eq!(config.tooltip, default.tooltip);
        assert_eq!(config.calendar, default.calendar);
        assert_eq!(config.app_menu, default.app_menu);
        assert_eq!(config.volume.panel_points, 16.0);
        assert_eq!(config.clock.background, default.clock.background);
    }

    #[test]
    fn what_is_set_stays_at_every_size() {
        let file = "[panel]\nsize = 84\nspacing = 2\n\
                    [launcher]\nicon_size = 24\npadding = [5, 5]\n\
                    [taskbar]\ntask_size = 34\n\
                    [volume]\nfont = \"Sans 12\"\n\
                    [clock]\nlines = [{ format = \"%H\", font = \"Sans 9\" }]\n";
        let config = Config::parse(file).unwrap();
        assert_eq!(config.panel.spacing, 2);
        assert_eq!(config.launcher.icon_size, 24);
        assert_eq!(config.launcher.padding, [5, 5]);
        // Its neighbour, not set, follows.
        assert_eq!(config.launcher.spacing, 2);
        assert_eq!(config.taskbar.task_size, 34);
        assert_eq!(config.taskbar.task_min_size, 36);
        assert_eq!(config.volume.font.size, 12.0);
        assert_eq!(config.volume.panel_points, 12.0);
        assert_eq!(config.clock.lines[0].font.size, 9.0);
        assert!(!config.clock.lines[0].fit);
    }

    #[test]
    fn the_drawn_battery_is_upright_unless_it_is_told_to_lie() {
        let orientation = |text: &str| Config::parse(text).unwrap().battery.orientation;
        assert_eq!(orientation(""), Orientation::Vertical);
        let lying = "[battery]\norientation = \"horizontal\"\n";
        assert_eq!(orientation(lying), Orientation::Horizontal);
        let upright = "[battery]\norientation = \"vertical\"\n";
        assert_eq!(orientation(upright), Orientation::Vertical);
        // No error with glyphs, and the same for the bar of every monitor.
        let file = format!("{lying}icons = [\"a\"]\n[[monitor]]\nname = \"b\"\nsize = 24\n");
        assert_eq!(orientation(&file), Orientation::Horizontal);
    }

    #[test]
    fn a_font_without_a_size_takes_that_of_its_place() {
        let font = |family: &str, size| Font {
            family: family.to_owned(),
            size,
        };
        let file = "[panel]\nsize = 84\n\
                    [battery]\nfont = \"Ubuntu Mono\"\n\
                    [volume]\nfont = \" Symbols Nerd Font Mono \"\n\
                    [menu]\nfont = \"Liberation Sans\"\n\
                    [calendar]\nheader_font = \"Sans\"\n\
                    [button.b]\nglyph = \"g\"\nfont = \"Sans\"\ncommand = \"c\"\n\
                    [script.s]\nexec = \"c\"\nfont = \"Sans\"\n\
                    [clock]\nlines = [{ format = \"%d\", font = \"Sans\" }, \
                    { format = \"%H\", font = \"IBM 3270 12\" }, \
                    { format = \"%M\", font = \"Sans\" }]\n";
        let config = Config::parse(file).unwrap();
        assert_eq!(config.battery.font, font("Ubuntu Mono", 30.0));
        assert_eq!(config.volume.font, font("Symbols Nerd Font Mono", 40.0));
        assert_eq!(config.volume.panel_points, 16.0);
        // A popup's stays.
        assert_eq!(config.menu.font, font("Liberation Sans", 10.0));
        assert_eq!(config.calendar.header_font, font("Sans", 10.0));
        let ButtonFace::Glyph { font: button, .. } = &config.buttons["b"].face else {
            panic!("a glyph");
        };
        assert_eq!(*button, font("Sans", 40.0));
        assert_eq!(config.scripts["s"].font, font("Sans", 18.0));
        let lines: Vec<_> = config
            .clock
            .lines
            .iter()
            .map(|l| (&l.font, l.fit))
            .collect();
        assert_eq!(
            lines,
            [
                (&font("Sans", 16.0), true),
                (&font("IBM 3270", 12.0), false),
                // As the built-in line there is none of: the last one's.
                (&font("Sans", 18.0), true),
            ]
        );
        for bad in ["", "12", "Sans 0", "Sans 201", "IBM 3270", "Sans -1"] {
            let what = error(&format!("[battery]\nfont = \"{bad}\""));
            assert!(what.contains("invalid font"), "{bad:?}: {what}");
        }
    }

    #[test]
    fn every_size_that_is_accepted_gives_sizes_that_are() {
        for size in 1..=1000 {
            for position in ["left", "top"] {
                let file = format!("[panel]\nsize = {size}\nposition = \"{position}\"\n");
                let config = Config::parse(&file).unwrap();
                let icons = [
                    config.launcher.icon_size,
                    config.tray.icon_size,
                    config.taskbar.task_size,
                    config.taskbar.task_min_size,
                ];
                assert!(icons.iter().all(|i| (1..=256).contains(i)), "{size}");
                assert!(config.taskbar.task_min_size <= config.taskbar.task_size);
                let points = config.volume.font.size;
                assert!((6.0..=200.0).contains(&points), "{size}: {points}");
            }
        }
    }

    #[test]
    fn a_monitor_follows_its_own_size_and_direction() {
        let file = "[panel]\nsize = 42\n[launcher]\nspacing = 3\n\
                    [[monitor]]\nname = \"a\"\nsize = 84\n\
                    [[monitor]]\nname = \"b\"\nposition = \"top\"\nsize = 24\n\
                    [[monitor]]\nname = \"c\"\nposition = \"right\"\n\
                    [[monitor]]\nname = \"d\"\nbar = false\nsize = 84\n";
        let config = Config::parse(file).unwrap();
        assert_eq!(config.launcher.icon_size, 24);
        let thick = config.for_monitor(0);
        assert_eq!((thick.panel.size, thick.panel.spacing), (84, 4));
        assert_eq!((thick.launcher.icon_size, thick.launcher.spacing), (48, 3));
        let flat = config.for_monitor(1);
        assert_eq!((flat.panel.size, flat.panel.position), (24, Edge::Top));
        assert_eq!(flat.launcher.icon_size, 14);
        assert_eq!(flat.clock.horizontal_lines[0].font.size, 7.5);
        let same = config.for_monitor(2);
        assert_eq!(same.panel.position, Edge::Right);
        assert_eq!(same.launcher.icon_size, 24);
        assert_eq!(config.monitors[3].panel, None);
        // The general size, which a section without one inherits, scales too.
        let file = "[panel]\nsize = 84\n[[monitor]]\nname = \"a\"\nsize = 42\n";
        let config = Config::parse(file).unwrap();
        assert_eq!(config.launcher.icon_size, 48);
        let back = config.for_monitor(0);
        assert_eq!((back.launcher.icon_size, back.panel.spacing), (24, 2));
    }

    #[test]
    fn the_tooltip_and_its_clock_format() {
        let config = Config::parse(
            "[tooltip]\nbackground = \"box\"\npadding = [1, 2]\nfont = \"Mono 9\"\n\
             color = \"#000000\"\nshow_delay = 500\nhide_delay = 100\n[clock]\ntooltip = \"\"\n",
        )
        .unwrap();
        let tooltip = &config.tooltip;
        assert_eq!(tooltip.background, config.clock.background);
        assert_eq!(tooltip.padding, [1, 2]);
        assert_eq!(tooltip.font.family, "Mono");
        assert_eq!(tooltip.color, Color::rgb(0, 100));
        assert_eq!((tooltip.show_delay, tooltip.hide_delay), (500, 100));
        assert_eq!(config.clock.tooltip, "");

        let redefined = Config::parse("[background.tooltip]\nfill = \"#010203\"\n").unwrap();
        let background = redefined.tooltip.background.unwrap();
        assert_eq!(background.normal.fill, Color::rgb(0x010203, 100));
        assert!(error("[tooltip]\nshow_delay = 60001\n").contains("show_delay"));
        assert!(error("[tooltip]\ndelay = 1\n").contains("delay"));
        assert!(error("[clock]\ntooltip = \"%!\"\n").contains("invalid time format"));
    }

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

    #[test]
    fn the_launcher_and_icon_keys() {
        let config = Config::parse(
            "[panel]\nicon_theme = \"hicolor\"\npressed_icon_asb = [90, -5, 0]\n\
             [launcher]\napps = [\"~/a.desktop\"]\nicon_size = 32\nbackground = \"none\"\n\
             padding = [1, 2]\nterminal = [\"foot\"]\n[background.item]\nfill = \"#000000\"\n",
        )
        .unwrap();
        assert_eq!(config.panel.icon_theme, "hicolor");
        assert_eq!(config.panel.pressed_icon_asb, Asb::new(90, -5, 0));
        assert_eq!(config.panel.hover_icon_asb, Asb::new(100, 0, 10));
        assert_eq!(config.launcher.apps, ["~/a.desktop"]);
        assert_eq!(config.launcher.icon_size, 32);
        assert_eq!(config.launcher.background, None);
        assert_eq!(config.launcher.padding, [1, 2]);
        assert_eq!(config.launcher.spacing, 1);
        assert_eq!(config.launcher.terminal, ["foot"]);
        let fill = config.launcher.icon_background.unwrap().normal.fill;
        assert_eq!(fill, Color::rgb(0, 100));
    }

    #[test]
    fn errors_name_line_and_key() {
        for (text, line, key) in [
            ("[panel]\nwidht = 1\n", "line 2", "widht"),
            ("[panle]\n", "line 1", "panle"),
            ("[panel]\nwidth = 0\n", "line 2", "width"),
            ("[panel]\nsize = 0\n", "line 2", "size"),
            ("[panel]\nsize = 30\nwidth = 30\n", "line 3", "panel.size"),
            ("[panel]\nposition = \"middle\"\n", "line 2", "position"),
            (
                "[battery]\norientation = \"flat\"\n",
                "line 2",
                "orientation",
            ),
            (
                "[clock]\nhorizontal_lines = []\n",
                "line 2",
                "clock.horizontal_lines",
            ),
            ("[panel]\nwidth = \"42\"\n", "line 2", "width"),
            ("[panel]\npadding = [1, -1]\n", "line 2", "padding"),
            ("[panel]\nitems = [\"clok\"]\n", "line 2", "items"),
            ("[clock]\n\ncolor = \"red\"\n", "line 3", "color"),
            (
                "[clock]\nbackground = \"nope\"\n",
                "line 2",
                "clock.background",
            ),
            (
                "[panel]\nbackground = \"nope\"\n",
                "line 2",
                "panel.background",
            ),
            ("[clock]\nlines = []\n", "line 2", "clock.lines"),
            (
                "[panel]\nhover_icon_asb = [101, 0, 0]\n",
                "line 2",
                "hover_icon_asb",
            ),
            ("[launcher]\nicon_asb = [100, 0]\n", "line 2", "icon_asb"),
            ("[launcher]\nicon_size = 0\n", "line 2", "icon_size"),
            ("[launcher]\nterminal = []\n", "line 2", "launcher.terminal"),
            (
                "[launcher]\nicon_background = \"no\"\n",
                "line 2",
                "launcher.icon_background",
            ),
            (
                "[clock]\nlines = [{ format = \"%H:%\", font = \"a 8\" }]\n",
                "line 2",
                "format",
            ),
            (
                "[clock]\nlines = [{ format = \"%H\", font = \"9\" }]\n",
                "line 2",
                "font",
            ),
            (
                "[taskbar]\nmouse_left = \"minimize\"\n",
                "line 2",
                "mouse_left",
            ),
            ("[taskbar]\ntask_size = 0\n", "line 2", "task_size"),
            (
                "[taskbar]\nactive_background = \"no\"\n",
                "line 2",
                "taskbar.active_background",
            ),
            ("[background.box]\nfil = \"#000000\"\n", "line 2", "fil"),
            (
                "[background.box]\nhover = { fill = \"#00\" }\n",
                "line 2",
                "fill",
            ),
        ] {
            let error = error(text);
            assert!(error.contains(line), "{text:?}: {error}");
            assert!(error.contains(key), "{text:?}: {error}");
        }
    }

    #[test]
    fn the_taskbar_is_configurable() {
        let config = Config::parse(
            "[taskbar]\ntask_size = 20\nmouse_scroll_up = \"none\"\nactive_background = \"none\"\n\
             minimized_icon_asb = [50, 0, 0]\n",
        )
        .unwrap();
        assert_eq!(config.taskbar.task_size, 20);
        assert_eq!(config.taskbar.mouse_scroll_up, Action::None);
        assert_eq!(config.taskbar.mouse_scroll_down, Action::Iconify);
        assert_eq!(config.taskbar.active_background, None);
        assert_eq!(config.taskbar.minimized_icon_asb, Asb::new(50, 0, 0));
    }

    #[test]
    fn the_box_of_the_current_workspace_has_its_own_background() {
        let default = Config::default().taskbar;
        assert_ne!(default.current_background, default.background);
        let config = Config::parse("[taskbar]\ncurrent_background = \"none\"\n").unwrap();
        assert_eq!(config.taskbar.current_background, None);
        // a redefined "active" is used
        let config = Config::parse("[background.active]\nfill = \"#010203 50\"\n").unwrap();
        assert_ne!(
            config.taskbar.current_background,
            default.current_background
        );
        assert!(Config::parse("[taskbar]\ncurrent_background = \"nope\"\n").is_err());
    }

    #[test]
    fn the_volume_is_off_by_default_and_configurable() {
        let default = Config::default();
        assert!(!default.panel.items.contains(&Item::Volume));
        let config = Config::parse(
            "[panel]\nitems = [\"volume\"]\n[volume]\nstep = 2\nmax = 150\ncommand = \"\"\n\
             percentage = true\nicons = [\"a\"]\nbluetooth_icon = \"\"\n",
        )
        .unwrap();
        assert_eq!(config.panel.items, [Item::Volume]);
        let volume = config.volume;
        assert_eq!((volume.step, volume.max, volume.percentage), (2, 150, true));
        assert_eq!((volume.command, volume.icons), (None, vec!["a".to_owned()]));
        // A click opens the panel unless a command is set, as an older file may.
        assert_eq!(default.volume.command, None);
        assert_eq!(default.volume.mixer_command.as_deref(), Some("pavucontrol"));
        let old = Config::parse("[volume]\ncommand = \"pavucontrol\"\n").unwrap();
        assert_eq!(old.volume.command.as_deref(), Some("pavucontrol"));
        let none = Config::parse("[volume]\nmixer_command = \"\"\n").unwrap();
        assert_eq!(none.volume.mixer_command, None);
        for bad in [
            "step = 0",
            "step = 101",
            "max = 0",
            "max = 151",
            "icons = []",
        ] {
            let key = bad.split(' ').next().unwrap();
            assert!(error(&format!("[volume]\n{bad}\n")).contains(key), "{bad}");
        }
    }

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
    fn a_missing_explicit_file_is_an_error() {
        let error = Config::load(Some(Path::new("/nonexistent/specbar.toml"))).unwrap_err();
        assert!(error.starts_with("/nonexistent/specbar.toml: "), "{error}");
        assert!(Config::load(Some(Path::new("/dev/zero"))).is_err());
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
