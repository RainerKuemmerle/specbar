//! The defaults: what a setting is without a key of its own.

use std::collections::BTreeMap;
use std::time::Duration;

use jiff::civil::Weekday;

use super::*;
use crate::asb::Asb;
use crate::calendar::{Months, Numbering};
use crate::script;
use crate::sizes::Sizes;
use crate::style::{Background, Color, Paint};
use crate::theme::Palette;

/// The largest glyph of a mute button of the volume panel.
pub(super) const PANEL_POINTS: f32 = 16.0;

/// The backgrounds of the reference tint2 setup, in the colours of `palette`.
pub(super) fn builtin_backgrounds(palette: &Palette) -> BTreeMap<String, Background> {
    let role = |name| palette.role(name);
    let faded = |name, opacity| Color {
        a: Color::rgb(0, opacity).a,
        ..palette.role(name)
    };
    let rest = Paint {
        fill: role("surface"),
        border: role("border"),
    };
    let box_ = Background {
        border_width: Background::BORDER_WIDTH,
        radius: 0,
        normal: rest,
        hover: rest,
        pressed: Paint {
            fill: role("pressed"),
            border: role("pressed-border"),
        },
    };
    let step = |fill, border| Paint {
        fill: faded("highlight", fill),
        border: faded("highlight-border", border),
    };
    [
        ("box", box_),
        (
            "active",
            Background::flat(role("selected"), role("selected-border")),
        ),
        (
            "task-active",
            Background::flat(role("active"), role("active-border")),
        ),
        (
            "item",
            Background {
                border_width: Background::BORDER_WIDTH,
                radius: 0,
                normal: step(0, 0),
                hover: step(30, 30),
                pressed: step(70, 70),
            },
        ),
        (
            "cell",
            Background {
                border_width: Background::BORDER_WIDTH,
                radius: 0,
                // Quieter than "active", so that the current cell stands out from a hovered one.
                normal: step(0, 15),
                hover: step(15, 30),
                pressed: step(70, 70),
            },
        ),
        ("tooltip", Background::flat(role("surface"), role("border"))),
    ]
    .into_iter()
    .map(|(name, background)| (name.to_owned(), background))
    .collect()
}

/// The font of everything on the bar and in the calendar and the display.
fn mono(points: f32) -> Font {
    Font {
        family: "monospace".to_owned(),
        size: points,
    }
}

/// The format of a further clock of the calendar without one.
pub(super) const WORLD_CLOCK_FORMAT: &str = "%H:%M";

/// The font and colour of the glyph of a `[button.NAME]`.
pub(super) fn button_glyph(palette: &Palette, sizes: Sizes) -> (Font, Color) {
    (mono(sizes.points(20.0)), palette.role("text"))
}

/// A `[group.NAME]` of which only `items` are said; `named` are the backgrounds.
pub(super) fn group(name: &str, sizes: Sizes, named: &BTreeMap<String, Background>) -> Group {
    Group {
        name: name.to_owned(),
        items: Vec::new(),
        background: named.get("box").copied(),
        padding: [sizes.length(1); 2],
        spacing: sizes.length(2),
        mark: named.get("item").copied(),
    }
}

/// A `[script.NAME]` of which only `exec` is said. There is none without a table, so it is not
/// part of [`Config::themed`]; `named` are the backgrounds, as for the others.
pub(super) fn script(
    palette: &Palette,
    sizes: Sizes,
    named: &BTreeMap<String, Background>,
) -> Script {
    let states = [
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
    Script {
        spec: script::Spec {
            exec: String::new(),
            interval: None,
            timeout: Duration::from_secs(10),
            environment: Default::default(),
        },
        translations: None,
        background: named.get("box").copied(),
        padding: [sizes.length(1); 2],
        font: mono(sizes.points(9.0)),
        color: palette.role("text"),
        icon: String::new(),
        icon_size: sizes.icon(20),
        glyph: String::new(),
        glyphs: Vec::new(),
        glyph_font: mono(sizes.points(15.0)),
        max_lines: 3,
        max_length: 40,
        tooltip: String::new(),
        states,
        failed_color: palette.role("dimmed"),
        command: None,
        middle_command: None,
        right_command: None,
        scroll_up_command: None,
        scroll_down_command: None,
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::themed(&Palette::default(), Sizes::default())
    }
}

impl Config {
    /// The built-in defaults, in the colours of `palette` and with the sizes of a bar of
    /// `sizes`. What is on the bar takes its lengths and points from there; popups do not.
    pub fn themed(palette: &Palette, sizes: Sizes) -> Self {
        let role = |name| palette.role(name);
        let length = |n| sizes.length(n);
        let lengths = |[x, y]: [u32; 2]| [sizes.length(x), sizes.length(y)];
        // Brightening would fade the dark marks of a light theme.
        let lift: i8 = if palette.light { -1 } else { 1 };
        // Of what is on the bar.
        let on_bar = |points| mono(sizes.points(points));
        let line = |format: &str, points| Line {
            format: format.to_owned(),
            font: on_bar(points),
            zone: None,
            fit: true,
        };
        let calendar_font = mono(10.0);
        // The backgrounds are set below, by name.
        let mut config = Self {
            language: String::new(),
            buttons: BTreeMap::new(),
            button_boxes: Vec::new(),
            scripts: BTreeMap::new(),
            script_items: Vec::new(),
            groups: Vec::new(),
            monitors: Vec::new(),
            alert_color: role("alert"),
            panel: Panel {
                position: Edge::default(),
                size: sizes.size,
                items: vec![
                    Item::Launcher,
                    Item::Taskbar,
                    Item::Tray,
                    Item::Battery,
                    Item::Clock,
                ],
                padding: [0, 0],
                spacing: length(2),
                background: None,
                icon_theme: "Adwaita".to_owned(),
                symbolic_icon_color: role("text"),
                hover_icon_asb: Asb::new(100, 0, 10 * lift),
                pressed_icon_asb: Asb::new(100, 0, 25 * lift),
            },
            launcher: Launcher {
                // Nobody's applications: the box appears once some are named.
                apps: Vec::new(),
                icon_size: sizes.icon(24),
                background: None,
                icon_background: None,
                padding: lengths([5, 5]),
                spacing: length(1),
                icon_asb: Asb::IDENTITY,
                terminal: vec!["x-terminal-emulator".to_owned(), "-e".to_owned()],
            },
            taskbar: Taskbar {
                background: None,
                padding: [0, 0],
                spacing: length(1),
                task_size: sizes.icon(34),
                task_min_size: sizes.icon(18),
                task_padding: length(4),
                task_background: None,
                active_background: None,
                minimized_background: None,
                current_background: None,
                icon_asb: Asb::new(90, 0, 0),
                active_icon_asb: Asb::IDENTITY,
                minimized_icon_asb: Asb::new(35, 0, 0),
                mouse_left: Action::ToggleIconify,
                mouse_middle: Action::Close,
                mouse_right: Action::MaximizeRestore,
                mouse_scroll_up: Action::Toggle,
                mouse_scroll_down: Action::Iconify,
            },
            clock: Clock {
                background: None,
                padding: lengths([1, 1]),
                spacing: 0,
                color: role("text"),
                command: ClockClick::Calendar(Months::One),
                middle_command: ClockClick::Calendar(Months::Three),
                right_command: ClockClick::Calendar(Months::Twelve),
                tooltip: "%Y-%m-%d %H:%M:%S".to_owned(),
                tooltip_zone: None,
                names: None,
                lines: vec![line("%d %b", 8.0), line("%H:%M", 9.0)],
                horizontal_lines: vec![line("%d %b  %H:%M", 9.0)],
            },
            calendar: Calendar {
                background: None,
                padding: [6, 6],
                font: calendar_font.clone(),
                header_font: calendar_font.clone(),
                weekday_font: calendar_font,
                color: role("text"),
                dimmed_color: role("dimmed"),
                weekend_color: role("weekend"),
                week_color: role("subtext"),
                weekend: vec![Weekday::Saturday, Weekday::Sunday],
                header_background: None,
                label_background: None,
                today_background: None,
                hover_background: None,
                grid: true,
                grid_color: role("grid"),
                week_numbers: Some(Numbering::Iso),
                first_weekday: None,
                weekdays: Weekdays::Short,
                date_format: "%Y-%m-%d".to_owned(),
                names: None,
                zone: None,
                clocks: Vec::new(),
            },
            osd: Osd {
                show: Vec::new(),
                position: OsdPosition::Bottom,
                margin: 60,
                monitor: String::new(),
                timeout: 1500,
                size: [280, 44],
                font: mono(11.0),
                background: None,
                color: role("text"),
                muted_color: role("muted"),
                bar_color: role("accent"),
                track_color: role("grid"),
                over_color: role("warning"),
            },
            tray: Tray {
                background: None,
                icon_background: None,
                padding: lengths([5, 5]),
                spacing: length(1),
                icon_size: sizes.icon(24),
                icon_asb: Asb::IDENTITY,
            },
            menu: Menu {
                background: None,
                item_background: None,
                padding: [3, 3],
                font: Font {
                    family: "sans-serif".to_owned(),
                    size: 10.0,
                },
                color: role("text"),
                disabled_color: role("dimmed"),
                submenu_delay: 200,
            },
            app_menu: AppMenu {
                width: 280,
                lock_command: None,
                logout_command: None,
                suspend_command: None,
                restart_command: None,
                shutdown_command: None,
            },
            battery: Battery {
                background: None,
                padding: lengths([1, 1]),
                font: on_bar(15.0),
                icons: [
                    "\u{f008e}",
                    "\u{f007b}",
                    "\u{f007c}",
                    "\u{f007d}",
                    "\u{f007e}",
                    "\u{f007f}",
                    "\u{f0080}",
                    "\u{f0081}",
                    "\u{f0082}",
                    "\u{f0079}",
                ]
                .map(str::to_owned)
                .to_vec(),
                charging_icon: Some("\u{f0084}".to_owned()),
                plugged_icon: Some("\u{f1e6}".to_owned()),
                color: role("good"),
                sign_color: role("text"),
                warning_color: role("warning"),
                critical_color: role("critical"),
                warning: 10,
                critical: 5,
                low: 10,
                tooltip: true,
                low_command: Some(r#"notify-send -u critical "Battery low""#.to_owned()),
                ac_connected_command: Some(r#"notify-send -u normal "AC connected""#.to_owned()),
                ac_disconnected_command: Some(
                    r#"notify-send -u normal "AC disconnected""#.to_owned(),
                ),
                command: None,
                orientation: Orientation::Vertical,
            },
            volume: Volume {
                background: None,
                padding: lengths([1, 1]),
                font: on_bar(20.0),
                panel_points: PANEL_POINTS,
                icons: ["\u{f057f}", "\u{f0580}", "\u{f057e}"]
                    .map(str::to_owned)
                    .to_vec(),
                muted_icon: "\u{f0581}".to_owned(),
                bluetooth_icon: "\u{f0970}".to_owned(),
                color: role("text"),
                muted_color: role("muted"),
                step: 5,
                max: 100,
                tooltip: true,
                percentage: false,
                percentage_font: on_bar(8.0),
                command: None,
                mixer_command: Some("pavucontrol".to_owned()),
                slider_color: role("accent"),
                track_color: role("grid"),
            },
            microphone_in_use: Microphone {
                background: None,
                padding: lengths([1, 1]),
                font: on_bar(20.0),
                panel_points: PANEL_POINTS,
                icon: "\u{f036c}".to_owned(),
                muted_icon: "\u{f036d}".to_owned(),
                color: role("warning"),
                muted_color: role("muted"),
                tooltip: true,
            },
            brightness: Brightness {
                background: None,
                padding: lengths([1, 1]),
                font: on_bar(20.0),
                icons: ["\u{f00de}", "\u{f00df}", "\u{f00e0}"]
                    .map(str::to_owned)
                    .to_vec(),
                color: role("text"),
                step: 5,
                min: 5,
                tooltip: true,
                percentage: true,
                percentage_font: on_bar(8.0),
                device: String::new(),
                command: None,
            },
            keyboard_layout: KeyboardLayout {
                background: None,
                padding: lengths([1, 3]),
                font: on_bar(9.0),
                color: role("text"),
                tooltip: true,
                names: BTreeMap::new(),
            },
            media: Media {
                background: None,
                padding: lengths([1, 3]),
                font: on_bar(9.0),
                glyph_font: on_bar(15.0),
                color: role("text"),
                paused_color: role("subtext"),
                playing_icon: "\u{f040a}".to_owned(),
                paused_icon: "\u{f03e4}".to_owned(),
                max_length: 30,
                tooltip: true,
                exclude: Vec::new(),
            },
            keep_awake: KeepAwake {
                background: None,
                active_background: None,
                padding: lengths([1, 1]),
                font: on_bar(20.0),
                icon: "\u{f06ca}".to_owned(),
                active_icon: "\u{f0176}".to_owned(),
                color: role("muted"),
                active_color: role("warning"),
                tooltip: true,
            },
            workspaces: Indicator {
                background: None,
                cell_background: None,
                current_background: None,
                padding: lengths([3, 3]),
                spacing: length(1),
                cell_size: lengths([24, 20]),
                rows: 0,
                columns: 0,
                label: Label::Number,
                font: on_bar(9.0),
                color: role("text"),
                tooltip: true,
                mark_occupied: false,
                mark_color: role("text"),
            },
            tooltip: Tooltip {
                background: None,
                padding: [3, 3],
                font: Font {
                    family: "sans-serif".to_owned(),
                    size: 10.0,
                },
                color: role("text"),
                show_delay: 0,
                hide_delay: 0,
            },
        };
        config.set_default_backgrounds(&builtin_backgrounds(palette));
        config
    }

    /// Which background each part of the bar has without a key of its own: the only list of
    /// them, for the built-in defaults and again once a file has redefined some of `named`.
    pub(super) fn set_default_backgrounds(&mut self, named: &BTreeMap<String, Background>) {
        let get = |name| named.get(name).copied();
        self.clock.background = get("box");
        self.launcher.background = get("box");
        self.taskbar.background = get("box");
        self.tray.background = get("box");
        self.battery.background = get("box");
        self.volume.background = get("box");
        self.microphone_in_use.background = get("box");
        self.brightness.background = get("box");
        self.keep_awake.background = get("box");
        self.keyboard_layout.background = get("box");
        self.media.background = get("box");
        self.workspaces.background = get("box");
        self.launcher.icon_background = get("item");
        self.taskbar.task_background = get("item");
        self.taskbar.minimized_background = get("item");
        self.menu.item_background = get("item");
        self.calendar.hover_background = get("item");
        self.taskbar.current_background = get("active");
        self.keep_awake.active_background = get("active");
        self.calendar.header_background = get("active");
        self.calendar.label_background = get("active");
        self.workspaces.current_background = get("active");
        self.taskbar.active_background = get("task-active");
        self.calendar.today_background = get("task-active");
        self.workspaces.cell_background = get("cell");
        self.tooltip.background = get("tooltip");
        self.menu.background = get("tooltip");
        self.calendar.background = get("tooltip");
        self.osd.background = get("tooltip");
    }
}

#[cfg(test)]
mod tests {
    use crate::config::defaults::builtin_backgrounds;
    use crate::config::{ButtonFace, Config};
    use crate::style::Color;
    use crate::theme::Palette;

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
    fn an_empty_file_is_the_default() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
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
}
