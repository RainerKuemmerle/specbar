//! The tables of what is shown over the desktop: `[osd]`, `[menu]`, `[app_menu]` and
//! `[tooltip]`.

use super::{Reader, set_given};
use crate::config::tables::{FileAppMenu, FileMenu, FileOsd, FileTooltip};
use crate::config::{AppMenu, Menu, Osd, Tooltip};

impl Reader<'_> {
    pub(super) fn osd(&self, osd: FileOsd, target: &mut Osd) {
        if let Some(show) = osd.show {
            target.show = show;
        }
        target.position = osd.position.unwrap_or(target.position);
        target.margin = osd.margin.map_or(target.margin, |v| v.0);
        if let Some(monitor) = osd.monitor {
            target.monitor = monitor;
        }
        target.timeout = osd.timeout.map_or(target.timeout, |v| v.0);
        target.size = osd.size.map_or(target.size, |s| s.map(|s| s.0));
        if let Some(font) = osd.font {
            font.set(&mut target.font);
        }
        if let Some(name) = osd.background
            && let Some(found) = self.background("osd.background", name)
        {
            target.background = found;
        }
        for (key, value, color) in [
            ("color", osd.color, &mut target.color),
            ("muted_color", osd.muted_color, &mut target.muted_color),
            ("bar_color", osd.bar_color, &mut target.bar_color),
            ("track_color", osd.track_color, &mut target.track_color),
        ] {
            self.colour(&format!("osd.{key}"), value, color);
        }
    }

    pub(super) fn menu(&self, menu: FileMenu, target: &mut Menu) {
        if let Some(name) = menu.background
            && let Some(found) = self.background("menu.background", name)
        {
            target.background = found;
        }
        if let Some(name) = menu.item_background
            && let Some(found) = self.background("menu.item_background", name)
        {
            target.item_background = found;
        }
        if let Some(padding) = menu.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = menu.font {
            font.set(&mut target.font);
        }
        self.colour("menu.color", menu.color, &mut target.color);
        self.colour(
            "menu.disabled_color",
            menu.disabled_color,
            &mut target.disabled_color,
        );
        if let Some(delay) = menu.submenu_delay {
            target.submenu_delay = delay.0;
        }
    }

    pub(super) fn app_menu(&self, table: FileAppMenu, target: &mut AppMenu) {
        target.width = table.width.map_or(target.width, |w| w.0);
        for (value, command) in [
            (table.lock_command, &mut target.lock_command),
            (table.logout_command, &mut target.logout_command),
            (table.suspend_command, &mut target.suspend_command),
            (table.restart_command, &mut target.restart_command),
            (table.shutdown_command, &mut target.shutdown_command),
        ] {
            set_given(value, command);
        }
    }

    pub(super) fn tooltip(&self, tooltip: FileTooltip, target: &mut Tooltip) {
        if let Some(name) = tooltip.background
            && let Some(found) = self.background("tooltip.background", name)
        {
            target.background = found;
        }
        if let Some(padding) = tooltip.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(font) = tooltip.font {
            font.set(&mut target.font);
        }
        self.colour("tooltip.color", tooltip.color, &mut target.color);
        if let Some(delay) = tooltip.show_delay {
            target.show_delay = delay.0;
        }
        if let Some(delay) = tooltip.hide_delay {
            target.hide_delay = delay.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::config::error;
    use crate::config::{Config, OsdPosition, OsdShow};
    use crate::style::Color;
    use crate::theme::Palette;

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
}
