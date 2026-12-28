//! The file as written, table by table. Every key is optional.

use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Spanned;

use super::values::{Bounded, Day, FirstWeekday, FontSpec, Format, Glyph, WeekNumbers};
use super::{Action, Edge, Label, Orientation, OsdPosition, OsdShow, Weekdays};
use crate::asb::Asb;
use crate::theme::ColorRef;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct File {
    pub(super) language: Option<Spanned<String>>,
    pub(super) theme: Option<Spanned<String>>,
    pub(super) accent: Option<Spanned<ColorRef>>,
    pub(super) palette: BTreeMap<String, Spanned<ColorRef>>,
    pub(super) panel: FilePanel,
    pub(super) clock: FileClock,
    pub(super) calendar: FileCalendar,
    pub(super) launcher: FileLauncher,
    pub(super) taskbar: FileTaskbar,
    pub(super) tooltip: FileTooltip,
    pub(super) tray: FileTray,
    pub(super) menu: FileMenu,
    pub(super) app_menu: FileAppMenu,
    pub(super) battery: FileBattery,
    pub(super) volume: FileVolume,
    pub(super) microphone_in_use: FileMicrophone,
    pub(super) brightness: FileBrightness,
    pub(super) keep_awake: FileKeepAwake,
    pub(super) keyboard_layout: FileKeyboardLayout,
    pub(super) media: FileMedia,
    pub(super) osd: FileOsd,
    pub(super) workspaces: FileIndicator,
    pub(super) button: BTreeMap<String, Spanned<FileButton>>,
    pub(super) script: BTreeMap<String, Spanned<FileScript>>,
    pub(super) group: BTreeMap<String, Spanned<FileGroup>>,
    pub(super) background: BTreeMap<String, FileBackground>,
    pub(super) monitor: Vec<Spanned<FileMonitor>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileGroup {
    pub(super) items: Option<Vec<Spanned<String>>>,
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) spacing: Option<Bounded<0, 1000>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileMonitor {
    pub(super) name: Option<String>,
    pub(super) description: Option<String>,
    pub(super) bar: Option<bool>,
    pub(super) position: Option<Edge>,
    pub(super) size: Option<Bounded<1, 1000>>,
    pub(super) items: Option<Vec<Spanned<String>>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileBattery {
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) icons: Option<Spanned<Vec<Glyph>>>,
    pub(super) charging_icon: Option<Glyph>,
    pub(super) plugged_icon: Option<Glyph>,
    pub(super) orientation: Option<Orientation>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) sign_color: Option<Spanned<ColorRef>>,
    pub(super) warning_color: Option<Spanned<ColorRef>>,
    pub(super) critical_color: Option<Spanned<ColorRef>>,
    pub(super) warning: Option<Bounded<0, 100>>,
    pub(super) critical: Option<Bounded<0, 100>>,
    pub(super) low: Option<Bounded<0, 100>>,
    pub(super) tooltip: Option<bool>,
    pub(super) low_command: Option<String>,
    pub(super) ac_connected_command: Option<String>,
    pub(super) ac_disconnected_command: Option<String>,
    pub(super) command: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileButton {
    pub(super) icon: Option<String>,
    pub(super) glyph: Option<Glyph>,
    pub(super) font: Option<FontSpec>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) command: Option<String>,
    pub(super) menu: Option<FileButtonMenu>,
    pub(super) middle_command: Option<String>,
    pub(super) right_command: Option<String>,
    pub(super) scroll_up_command: Option<String>,
    pub(super) scroll_down_command: Option<String>,
    pub(super) tooltip: Option<String>,
}

/// The menus that a button can open.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum FileButtonMenu {
    Apps,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileScript {
    pub(super) exec: Option<String>,
    pub(super) translations: Option<String>,
    pub(super) interval: Option<Bounded<0, 86400>>,
    pub(super) timeout: Option<Bounded<1, 3600>>,
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) icon: Option<String>,
    pub(super) icon_size: Option<Bounded<1, 256>>,
    pub(super) glyph: Option<Glyph>,
    pub(super) glyphs: Option<Spanned<Vec<Glyph>>>,
    pub(super) glyph_font: Option<FontSpec>,
    pub(super) max_lines: Option<Bounded<1, 8>>,
    pub(super) max_length: Option<Bounded<1, 256>>,
    pub(super) tooltip: Option<String>,
    pub(super) states: BTreeMap<String, Spanned<ColorRef>>,
    pub(super) command: Option<String>,
    pub(super) middle_command: Option<String>,
    pub(super) right_command: Option<String>,
    pub(super) scroll_up_command: Option<String>,
    pub(super) scroll_down_command: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileVolume {
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) icons: Option<Spanned<Vec<Glyph>>>,
    pub(super) muted_icon: Option<Glyph>,
    pub(super) bluetooth_icon: Option<Glyph>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) muted_color: Option<Spanned<ColorRef>>,
    pub(super) step: Option<Bounded<1, 100>>,
    pub(super) max: Option<Bounded<1, 150>>,
    pub(super) tooltip: Option<bool>,
    pub(super) percentage: Option<bool>,
    pub(super) percentage_font: Option<FontSpec>,
    pub(super) command: Option<String>,
    pub(super) mixer_command: Option<String>,
    pub(super) slider_color: Option<Spanned<ColorRef>>,
    pub(super) track_color: Option<Spanned<ColorRef>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileMicrophone {
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) icon: Option<Glyph>,
    pub(super) muted_icon: Option<Glyph>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) muted_color: Option<Spanned<ColorRef>>,
    pub(super) tooltip: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileBrightness {
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) icons: Option<Spanned<Vec<Glyph>>>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) step: Option<Bounded<1, 100>>,
    pub(super) min: Option<Bounded<1, 100>>,
    pub(super) tooltip: Option<bool>,
    pub(super) percentage: Option<bool>,
    pub(super) percentage_font: Option<FontSpec>,
    pub(super) device: Option<String>,
    pub(super) command: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileKeepAwake {
    pub(super) background: Option<Spanned<String>>,
    pub(super) active_background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) icon: Option<Glyph>,
    pub(super) active_icon: Option<Glyph>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) active_color: Option<Spanned<ColorRef>>,
    pub(super) tooltip: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileKeyboardLayout {
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) tooltip: Option<bool>,
    pub(super) names: BTreeMap<String, Glyph>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileMedia {
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) glyph_font: Option<FontSpec>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) paused_color: Option<Spanned<ColorRef>>,
    pub(super) playing_icon: Option<Glyph>,
    pub(super) paused_icon: Option<Glyph>,
    pub(super) max_length: Option<Bounded<1, 256>>,
    pub(super) tooltip: Option<bool>,
    pub(super) exclude: Option<Vec<String>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileOsd {
    pub(super) show: Option<Vec<OsdShow>>,
    pub(super) position: Option<OsdPosition>,
    pub(super) margin: Option<Bounded<0, 4000>>,
    pub(super) monitor: Option<String>,
    pub(super) timeout: Option<Bounded<100, 60000>>,
    pub(super) size: Option<[Bounded<20, 2000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) background: Option<Spanned<String>>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) muted_color: Option<Spanned<ColorRef>>,
    pub(super) bar_color: Option<Spanned<ColorRef>>,
    pub(super) track_color: Option<Spanned<ColorRef>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileMenu {
    pub(super) background: Option<Spanned<String>>,
    pub(super) item_background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) disabled_color: Option<Spanned<ColorRef>>,
    pub(super) submenu_delay: Option<Bounded<0, 5000>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileAppMenu {
    pub(super) width: Option<Bounded<160, 800>>,
    pub(super) lock_command: Option<String>,
    pub(super) logout_command: Option<String>,
    pub(super) suspend_command: Option<String>,
    pub(super) restart_command: Option<String>,
    pub(super) shutdown_command: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileIndicator {
    pub(super) background: Option<Spanned<String>>,
    pub(super) cell_background: Option<Spanned<String>>,
    pub(super) current_background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) spacing: Option<Bounded<0, 1000>>,
    pub(super) cell_size: Option<[Bounded<1, 1000>; 2]>,
    pub(super) rows: Option<Bounded<0, 64>>,
    pub(super) columns: Option<Spanned<Bounded<0, 64>>>,
    pub(super) label: Option<Label>,
    pub(super) font: Option<FontSpec>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) tooltip: Option<bool>,
    pub(super) mark_occupied: Option<bool>,
    pub(super) mark_color: Option<Spanned<ColorRef>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileTray {
    pub(super) background: Option<Spanned<String>>,
    pub(super) icon_background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) spacing: Option<Bounded<0, 1000>>,
    pub(super) icon_size: Option<Bounded<1, 256>>,
    pub(super) icon_asb: Option<Asb>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileTooltip {
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) show_delay: Option<Bounded<0, 60000>>,
    pub(super) hide_delay: Option<Bounded<0, 60000>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FilePanel {
    pub(super) position: Option<Edge>,
    pub(super) size: Option<Bounded<1, 1000>>,
    /// The old name of `size`.
    pub(super) width: Option<Spanned<Bounded<1, 1000>>>,
    pub(super) items: Option<Vec<Spanned<String>>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) spacing: Option<Bounded<0, 1000>>,
    pub(super) background: Option<Spanned<String>>,
    pub(super) icon_theme: Option<String>,
    pub(super) symbolic_icon_color: Option<Spanned<ColorRef>>,
    pub(super) hover_icon_asb: Option<Asb>,
    pub(super) pressed_icon_asb: Option<Asb>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileLauncher {
    pub(super) apps: Option<Vec<Spanned<String>>>,
    pub(super) icon_size: Option<Bounded<1, 256>>,
    pub(super) background: Option<Spanned<String>>,
    pub(super) icon_background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) spacing: Option<Bounded<0, 1000>>,
    pub(super) icon_asb: Option<Asb>,
    pub(super) terminal: Option<Spanned<Vec<String>>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileTaskbar {
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) spacing: Option<Bounded<0, 1000>>,
    pub(super) task_size: Option<Bounded<1, 256>>,
    pub(super) task_min_size: Option<Bounded<1, 256>>,
    pub(super) task_padding: Option<Bounded<0, 1000>>,
    pub(super) task_background: Option<Spanned<String>>,
    pub(super) active_background: Option<Spanned<String>>,
    pub(super) minimized_background: Option<Spanned<String>>,
    pub(super) current_background: Option<Spanned<String>>,
    pub(super) icon_asb: Option<Asb>,
    pub(super) active_icon_asb: Option<Asb>,
    pub(super) minimized_icon_asb: Option<Asb>,
    pub(super) mouse_left: Option<Action>,
    pub(super) mouse_middle: Option<Action>,
    pub(super) mouse_right: Option<Action>,
    pub(super) mouse_scroll_up: Option<Action>,
    pub(super) mouse_scroll_down: Option<Action>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileClock {
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) spacing: Option<Bounded<0, 1000>>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) command: Option<Spanned<String>>,
    pub(super) middle_command: Option<Spanned<String>>,
    pub(super) right_command: Option<Spanned<String>>,
    pub(super) tooltip: Option<Format>,
    pub(super) timezone: Option<Spanned<String>>,
    pub(super) tooltip_timezone: Option<Spanned<String>>,
    pub(super) locale: Option<Spanned<String>>,
    pub(super) lines: Option<Spanned<Vec<FileLine>>>,
    pub(super) horizontal_lines: Option<Spanned<Vec<FileLine>>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileLine {
    pub(super) format: Format,
    pub(super) font: FontSpec,
    pub(super) timezone: Option<Spanned<String>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileCalendar {
    pub(super) background: Option<Spanned<String>>,
    pub(super) padding: Option<[Bounded<0, 1000>; 2]>,
    pub(super) font: Option<FontSpec>,
    pub(super) header_font: Option<FontSpec>,
    pub(super) weekday_font: Option<FontSpec>,
    pub(super) color: Option<Spanned<ColorRef>>,
    pub(super) dimmed_color: Option<Spanned<ColorRef>>,
    pub(super) weekend_color: Option<Spanned<ColorRef>>,
    pub(super) week_color: Option<Spanned<ColorRef>>,
    pub(super) weekend: Option<Vec<Day>>,
    pub(super) header_background: Option<Spanned<String>>,
    pub(super) label_background: Option<Spanned<String>>,
    pub(super) today_background: Option<Spanned<String>>,
    pub(super) hover_background: Option<Spanned<String>>,
    pub(super) grid: Option<bool>,
    pub(super) grid_color: Option<Spanned<ColorRef>>,
    pub(super) week_numbers: Option<WeekNumbers>,
    pub(super) first_weekday: Option<FirstWeekday>,
    pub(super) weekdays: Option<Weekdays>,
    pub(super) date_format: Option<Format>,
    pub(super) locale: Option<Spanned<String>>,
    pub(super) timezone: Option<Spanned<String>>,
    pub(super) clocks: Option<Spanned<Vec<FileWorldClock>>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileWorldClock {
    #[serde(default)]
    pub(super) label: String,
    pub(super) timezone: Option<Spanned<String>>,
    pub(super) format: Option<Format>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FileBackground {
    pub(super) fill: Option<Spanned<ColorRef>>,
    pub(super) border: Option<Spanned<ColorRef>>,
    pub(super) border_width: Option<Bounded<0, 100>>,
    pub(super) radius: Option<Bounded<0, 100>>,
    pub(super) hover: FilePaint,
    pub(super) pressed: FilePaint,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct FilePaint {
    pub(super) fill: Option<Spanned<ColorRef>>,
    pub(super) border: Option<Spanned<ColorRef>>,
}

#[cfg(test)]
mod tests {
    use crate::config::error;
    use crate::config::{ClockClick, Config, Item};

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
}
