//! The tables of what shows the machine's state: `[battery]`, `[volume]`, `[microphone_in_use]`,
//! `[brightness]`, `[keep_awake]`, `[keyboard_layout]` and `[media]`.

use super::{Invalid, Reader, glyphs};
use crate::config::defaults::PANEL_POINTS;
use crate::config::tables::{
    FileBattery, FileBrightness, FileKeepAwake, FileKeyboardLayout, FileMedia, FileMicrophone,
    FileVolume,
};
use crate::config::{Battery, Brightness, KeepAwake, KeyboardLayout, Media, Microphone, Volume};

impl Reader<'_> {
    pub(super) fn battery(
        &self,
        battery: FileBattery,
        target: &mut Battery,
    ) -> Result<(), Invalid> {
        if let Some(name) = battery.background {
            target.background = self.background("battery.background", name)?;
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
                target.icons = glyphs(self.text, "battery.icons", icons)?;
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
            self.colour(&format!("battery.{key}"), value, color)?;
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
        Ok(())
    }

    pub(super) fn volume(&self, volume: FileVolume, target: &mut Volume) -> Result<(), Invalid> {
        if let Some(name) = volume.background {
            target.background = self.background("volume.background", name)?;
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
            target.icons = glyphs(self.text, "volume.icons", icons)?;
        }
        for (value, glyph) in [
            (volume.muted_icon, &mut target.muted_icon),
            (volume.bluetooth_icon, &mut target.bluetooth_icon),
        ] {
            if let Some(value) = value {
                *glyph = value.0;
            }
        }
        self.colour("volume.color", volume.color, &mut target.color)?;
        self.colour(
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
        self.colour(
            "volume.slider_color",
            volume.slider_color,
            &mut target.slider_color,
        )?;
        self.colour(
            "volume.track_color",
            volume.track_color,
            &mut target.track_color,
        )?;
        Ok(())
    }

    pub(super) fn microphone_in_use(
        &self,
        microphone: FileMicrophone,
        target: &mut Microphone,
    ) -> Result<(), Invalid> {
        if let Some(name) = microphone.background {
            target.background = self.background("microphone_in_use.background", name)?;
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
        self.colour(
            "microphone_in_use.color",
            microphone.color,
            &mut target.color,
        )?;
        self.colour(
            "microphone_in_use.muted_color",
            microphone.muted_color,
            &mut target.muted_color,
        )?;
        target.tooltip = microphone.tooltip.unwrap_or(target.tooltip);
        Ok(())
    }

    pub(super) fn brightness(
        &self,
        brightness: FileBrightness,
        target: &mut Brightness,
    ) -> Result<(), Invalid> {
        if let Some(name) = brightness.background {
            target.background = self.background("brightness.background", name)?;
        }
        if let Some(padding) = brightness.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = brightness.font {
            font.set(&mut target.font);
        }
        if let Some(icons) = brightness.icons {
            target.icons = glyphs(self.text, "brightness.icons", icons)?;
        }
        self.colour("brightness.color", brightness.color, &mut target.color)?;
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
        Ok(())
    }

    pub(super) fn keep_awake(
        &self,
        awake: FileKeepAwake,
        target: &mut KeepAwake,
    ) -> Result<(), Invalid> {
        if let Some(name) = awake.background {
            target.background = self.background("keep_awake.background", name)?;
        }
        if let Some(name) = awake.active_background {
            target.active_background = self.background("keep_awake.active_background", name)?;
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
        self.colour("keep_awake.color", awake.color, &mut target.color)?;
        self.colour(
            "keep_awake.active_color",
            awake.active_color,
            &mut target.active_color,
        )?;
        target.tooltip = awake.tooltip.unwrap_or(target.tooltip);
        Ok(())
    }

    pub(super) fn keyboard_layout(
        &self,
        layouts: FileKeyboardLayout,
        target: &mut KeyboardLayout,
    ) -> Result<(), Invalid> {
        if let Some(name) = layouts.background {
            target.background = self.background("keyboard_layout.background", name)?;
        }
        if let Some(padding) = layouts.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = layouts.font {
            font.set(&mut target.font);
        }
        self.colour("keyboard_layout.color", layouts.color, &mut target.color)?;
        target.tooltip = layouts.tooltip.unwrap_or(target.tooltip);
        target.names = layouts
            .names
            .into_iter()
            .map(|(name, short)| (name, short.0))
            .collect();
        Ok(())
    }

    pub(super) fn media(&self, media: FileMedia, target: &mut Media) -> Result<(), Invalid> {
        if let Some(name) = media.background {
            target.background = self.background("media.background", name)?;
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
        self.colour("media.color", media.color, &mut target.color)?;
        self.colour(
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
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::config::error;
    use crate::config::{Config, Item, Orientation};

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
}
