//! The tables of what stands for windows and applications: `[workspaces]`, `[tray]`,
//! `[taskbar]` and `[launcher]`.

use std::collections::BTreeMap;

use toml::Spanned;

use super::{Invalid, Reader};
use crate::config::tables::{FileIndicator, FileLauncher, FileTaskbar, FileTray};
use crate::config::{BUTTON, Button, Indicator, Launcher, Taskbar, Tray};

impl Reader<'_> {
    pub(super) fn workspaces(
        &self,
        table: FileIndicator,
        target: &mut Indicator,
    ) -> Result<(), Invalid> {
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
                *background = self.background(&format!("workspaces.{key}"), name)?;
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
                return Err(self.invalid(at, what));
            }
        }
        target.label = table.label.unwrap_or(target.label);
        if let Some(font) = table.font {
            font.set(&mut target.font);
        }
        self.colour("workspaces.color", table.color, &mut target.color)?;
        target.tooltip = table.tooltip.unwrap_or(target.tooltip);
        target.mark_occupied = table.mark_occupied.unwrap_or(target.mark_occupied);
        self.colour(
            "workspaces.mark_color",
            table.mark_color,
            &mut target.mark_color,
        )?;
        Ok(())
    }

    pub(super) fn tray(&self, tray: FileTray, target: &mut Tray) -> Result<(), Invalid> {
        if let Some(name) = tray.background {
            target.background = self.background("tray.background", name)?;
        }
        if let Some(name) = tray.icon_background {
            target.icon_background = self.background("tray.icon_background", name)?;
        }
        if let Some(padding) = tray.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(spacing) = tray.spacing {
            target.spacing = spacing.0;
        }
        if let Some(size) = tray.icon_size {
            target.icon_size = size.0;
        }
        if let Some(asb) = tray.icon_asb {
            target.icon_asb = asb;
        }
        Ok(())
    }

    pub(super) fn taskbar(
        &self,
        taskbar: FileTaskbar,
        target: &mut Taskbar,
    ) -> Result<(), Invalid> {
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
                *background = self.background(&format!("taskbar.{key}"), name)?;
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
        Ok(())
    }

    pub(super) fn launcher(
        &self,
        launcher: FileLauncher,
        buttons: &BTreeMap<String, Button>,
        target: &mut Launcher,
    ) -> Result<(), Invalid> {
        if let Some(apps) = launcher.apps {
            for app in &apps {
                if let Some(list) = app.get_ref().strip_prefix(BUTTON) {
                    self.button_names("launcher.apps", app.span().start, list, buttons)?;
                }
            }
            target.apps = apps.into_iter().map(Spanned::into_inner).collect();
        }
        if let Some(size) = launcher.icon_size {
            target.icon_size = size.0;
        }
        if let Some(name) = launcher.background {
            target.background = self.background("launcher.background", name)?;
        }
        if let Some(name) = launcher.icon_background {
            target.icon_background = self.background("launcher.icon_background", name)?;
        }
        if let Some(padding) = launcher.padding {
            target.padding = padding.map(|p| p.0);
        }
        if let Some(spacing) = launcher.spacing {
            target.spacing = spacing.0;
        }
        if let Some(asb) = launcher.icon_asb {
            target.icon_asb = asb;
        }
        if let Some(terminal) = launcher.terminal {
            if terminal.get_ref().first().is_none_or(String::is_empty) {
                let what = "launcher.terminal: expected a program".to_owned();
                return Err(self.invalid(terminal.span().start, what));
            }
            target.terminal = terminal.into_inner();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::asb::Asb;
    use crate::config::{Action, Config, Item, Label};
    use crate::style::Color;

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
}
