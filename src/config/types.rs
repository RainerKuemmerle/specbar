//! What the bar uses: the settings, table by table, and what a `Config` answers.

use std::collections::BTreeMap;

use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use serde::Deserialize;

use crate::asb::Asb;
use crate::calendar::{Months, Numbering};
use crate::locale::Names;
use crate::script;
use crate::style::{Background, Color};

/// What refers to buttons in `panel.items` and `launcher.apps` begins with.
pub const BUTTON: &str = "button:";
/// What refers to a script in `panel.items` begins with.
pub const SCRIPT: &str = "script:";
/// What refers to a group in `panel.items` begins with.
pub const GROUP: &str = "group:";

/// A panel item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Launcher,
    /// One icon per window. Fills the space that the other items leave.
    Taskbar,
    /// The icons of applications that run in the background.
    Tray,
    /// The laptop battery; nothing on a machine without one.
    Battery,
    /// The volume of the default output; nothing without a sound server.
    Volume,
    /// A microphone while a program records from it; else nothing.
    MicrophoneInUse,
    /// The screen's backlight; nothing on a machine without one.
    Brightness,
    /// A button that keeps the session from going idle.
    KeepAwake,
    /// The keyboard's layout; nothing with one layout, or without the compositor's IPC for it.
    KeyboardLayout,
    /// What a media player plays; nothing without a player.
    Media,
    /// The workspaces and which one is current; nothing without the workspace protocol.
    Workspaces,
    Clock,
    /// A box of custom buttons: an index into [`Config::button_boxes`].
    Buttons(usize),
    /// What a command says: an index into [`Config::script_items`].
    Script(usize),
    /// Several items in one box: an index into [`Config::groups`].
    Group(usize),
}

/// The names of the items in the file.
pub(super) const ITEMS: [(&str, Item); 12] = [
    ("launcher", Item::Launcher),
    ("taskbar", Item::Taskbar),
    ("tray", Item::Tray),
    ("battery", Item::Battery),
    ("volume", Item::Volume),
    ("microphone-in-use", Item::MicrophoneInUse),
    ("brightness", Item::Brightness),
    ("keep-awake", Item::KeepAwake),
    ("keyboard-layout", Item::KeyboardLayout),
    ("media", Item::Media),
    ("workspaces", Item::Workspaces),
    ("clock", Item::Clock),
];

/// A `[group.NAME]`: items that share one box. Among its `items` there is no taskbar and no
/// group.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub items: Vec<Item>,
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    /// Between items.
    pub spacing: u32,
    /// Behind a member under the pointer or pressed: the background `item`, no key.
    pub mark: Option<Background>,
}

/// A button of the user's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub face: ButtonFace,
    /// On a left click.
    pub left: LeftClick,
    pub middle_command: Option<String>,
    pub right_command: Option<String>,
    pub scroll_up_command: Option<String>,
    pub scroll_down_command: Option<String>,
    /// Empty for none.
    pub tooltip: String,
}

/// What a left click on a button does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeftClick {
    /// Runs this with `sh -c`.
    Run(String),
    /// Opens the application menu: `menu = "apps"`.
    Apps,
}

/// The application menu, `[app_menu]`. Its looks are those of [`Menu`].
#[derive(Clone, Debug, PartialEq)]
pub struct AppMenu {
    /// Of the first level, in logical pixels.
    pub width: u32,
    pub lock_command: Option<String>,
    pub logout_command: Option<String>,
    pub suspend_command: Option<String>,
    pub restart_command: Option<String>,
    pub shutdown_command: Option<String>,
}

/// A `[script.NAME]`: a command whose output is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    pub spec: script::Spec,
    /// The folder of its translations, as written; `None` for the one beside the script. Not of
    /// `spec`: what the script is told of them is.
    pub translations: Option<String>,
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    pub font: Font,
    pub color: Color,
    /// A theme name or a path; empty for none.
    pub icon: String,
    pub icon_size: u32,
    /// Empty for none.
    pub glyph: String,
    /// From low to high `percentage`; empty for `glyph`.
    pub glyphs: Vec<String>,
    pub glyph_font: Font,
    /// Of the text in a vertical bar.
    pub max_lines: u32,
    /// Of the text in a horizontal bar, in characters.
    pub max_length: u32,
    /// Where the output has none.
    pub tooltip: String,
    /// The colour of the text and glyph for a class of the output.
    pub states: BTreeMap<String, Color>,
    /// While the last run has failed: the theme's `dimmed`, and no key.
    pub failed_color: Color,
    /// On a left click; `None` for nothing, as the four below.
    pub command: Option<String>,
    pub middle_command: Option<String>,
    pub right_command: Option<String>,
    pub scroll_up_command: Option<String>,
    pub scroll_down_command: Option<String>,
}

/// What a button shows.
#[derive(Clone, Debug, PartialEq)]
pub enum ButtonFace {
    /// A theme name or a path.
    Icon(String),
    Glyph {
        text: String,
        font: Font,
        color: Color,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Of the bar's own words; `""` for the session's. See `i18n::Words`.
    pub language: String,
    /// Of the sign on the bar for a file with a mistake: the theme's `alert`, no key.
    pub alert_color: Color,
    pub panel: Panel,
    pub clock: Clock,
    pub calendar: Calendar,
    pub launcher: Launcher,
    pub taskbar: Taskbar,
    pub tooltip: Tooltip,
    pub tray: Tray,
    pub menu: Menu,
    pub app_menu: AppMenu,
    pub battery: Battery,
    pub volume: Volume,
    pub microphone_in_use: Microphone,
    pub brightness: Brightness,
    pub keep_awake: KeepAwake,
    pub keyboard_layout: KeyboardLayout,
    pub media: Media,
    pub workspaces: Indicator,
    pub osd: Osd,
    /// `[button.NAME]`, by name.
    pub buttons: BTreeMap<String, Button>,
    /// `[script.NAME]`, by name.
    pub scripts: BTreeMap<String, Script>,
    /// `[group.NAME]`, in the order of the names.
    pub groups: Vec<Group>,
    /// The script of each `script:` item of `panel.items` and of the monitors' `items`.
    pub script_items: Vec<String>,
    /// The buttons of each box of `panel.items` and of the monitors' `items`.
    pub button_boxes: Vec<Vec<String>>,
    /// `[[monitor]]`, in the order of the file.
    pub monitors: Vec<Monitor>,
}

/// A `[[monitor]]` section: what one monitor does differently. It names the monitor by its
/// connector, by a part of its description, or both, which then must both match.
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub name: Option<String>,
    pub description: Option<String>,
    /// The general panel with the section's changes; `None` for no bar.
    pub panel: Option<Panel>,
    /// The configuration with the sizes of the section's bar, where they differ from those of
    /// `[panel]`.
    pub(super) sized: Option<Box<Config>>,
}

impl Monitor {
    fn matches(&self, name: &str, description: &str) -> bool {
        self.name.as_deref().is_none_or(|wanted| wanted == name)
            && self
                .description
                .as_deref()
                .is_none_or(|part| description.contains(part))
    }
}

/// What the cells of the workspace indicator say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Label {
    Number,
    Name,
    None,
}

/// The workspace indicator, `[workspaces]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Indicator {
    pub background: Option<Background>,
    pub cell_background: Option<Background>,
    pub current_background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    /// Between cells.
    pub spacing: u32,
    /// `[width, height]` of a cell on the screen.
    pub cell_size: [u32; 2],
    /// At most one of the two is not 0; with both 0 the cells follow the bar.
    pub rows: u32,
    pub columns: u32,
    pub label: Label,
    pub font: Font,
    pub color: Color,
    pub tooltip: bool,
    /// Needs the labwc IPC.
    pub mark_occupied: bool,
    pub mark_color: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Volume {
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    pub font: Font,
    /// Of the glyph on the panel's mute button, which does not follow the bar.
    pub panel_points: f32,
    /// Glyphs from quiet to loud, for equal steps of the level up to 100 %.
    pub icons: Vec<String>,
    pub muted_icon: String,
    /// Of a bluetooth output that is not muted; empty for the level's.
    pub bluetooth_icon: String,
    pub color: Color,
    pub muted_color: Color,
    /// Percent per notch of the wheel.
    pub step: u32,
    /// Percent beyond which scrolling does not go.
    pub max: u32,
    pub tooltip: bool,
    /// The number under the icon.
    pub percentage: bool,
    pub percentage_font: Font,
    /// Run by a left click instead of opening the panel.
    pub command: Option<String>,
    /// Run by the panel's last entry; without one there is no entry.
    pub mixer_command: Option<String>,
    /// Of the panel's sliders: the filled part and the rest.
    pub slider_color: Color,
    pub track_color: Color,
}

/// The item that shows that a program records.
#[derive(Clone, Debug, PartialEq)]
pub struct Microphone {
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    pub font: Font,
    /// As [`Volume::panel_points`].
    pub panel_points: f32,
    pub icon: String,
    pub muted_icon: String,
    pub color: Color,
    pub muted_color: Color,
    pub tooltip: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Brightness {
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    pub font: Font,
    /// Glyphs from dim to bright, for equal steps of the level.
    pub icons: Vec<String>,
    pub color: Color,
    /// Percent per notch of the wheel.
    pub step: u32,
    /// Percent below which scrolling does not go.
    pub min: u32,
    pub tooltip: bool,
    /// The number under the icon.
    pub percentage: bool,
    pub percentage_font: Font,
    /// Its name in `/sys/class/backlight`; empty to choose.
    pub device: String,
    /// On a left click.
    pub command: Option<String>,
}

/// A change that the on-screen display shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OsdShow {
    Volume,
    Microphone,
    Brightness,
    /// Mains power coming and going.
    Power,
    /// A switch of the keyboard layout.
    KeyboardLayout,
}

/// Where on the output the on-screen display is: centred along that edge, or in the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OsdPosition {
    Top,
    Bottom,
    Left,
    Right,
    #[serde(alias = "centre")]
    Center,
}

/// The on-screen display, `[osd]`. It is one for all monitors and its sizes do not follow a bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Osd {
    /// What it appears for; empty for none, and then there is no display.
    pub show: Vec<OsdShow>,
    pub position: OsdPosition,
    /// From the edge of `position`.
    pub margin: u32,
    /// The connector of the output it is on; empty to leave the choice to the compositor.
    pub monitor: String,
    /// Milliseconds after the last change.
    pub timeout: u32,
    /// `[width, height]`.
    pub size: [u32; 2],
    pub font: Font,
    pub background: Option<Background>,
    /// Of the symbol and the number.
    pub color: Color,
    /// Of symbol, number and level while muted.
    pub muted_color: Color,
    /// The filled part of the level bar and the rest of it.
    pub bar_color: Color,
    pub track_color: Color,
    /// Of the part above 100 %: the theme's `warning`, which no key of its own changes.
    pub over_color: Color,
}

/// The button that keeps the session from going idle.
#[derive(Clone, Debug, PartialEq)]
pub struct KeepAwake {
    pub background: Option<Background>,
    /// While it is on.
    pub active_background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    pub font: Font,
    pub icon: String,
    pub active_icon: String,
    pub color: Color,
    pub active_color: Color,
    pub tooltip: bool,
}

/// The active keyboard layout.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardLayout {
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    pub font: Font,
    pub color: Color,
    pub tooltip: bool,
    /// What to show in place of a layout's short name, by its full or XKB name.
    pub names: BTreeMap<String, String>,
}

/// What a media player plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Media {
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    /// Of the title and artist, in a horizontal bar.
    pub font: Font,
    pub glyph_font: Font,
    /// While it plays.
    pub color: Color,
    pub paused_color: Color,
    pub playing_icon: String,
    /// While it is paused or stopped.
    pub paused_icon: String,
    /// Characters of the title and artist.
    pub max_length: u32,
    pub tooltip: bool,
    /// Bus names without their common prefix, of players to leave out.
    pub exclude: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Battery {
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    pub font: Font,
    /// Glyphs from empty to full, for equal steps of the level. Empty: the bar draws the battery.
    pub icons: Vec<String>,
    /// `None`: drawn.
    pub charging_icon: Option<String>,
    /// On mains, neither charging nor full. `None`: drawn.
    pub plugged_icon: Option<String>,
    pub color: Color,
    /// Of the bolt and the plug on a drawn battery.
    pub sign_color: Color,
    pub warning_color: Color,
    pub critical_color: Color,
    /// Percent; a discharging battery at or below these gets their colours.
    pub warning: u32,
    pub critical: u32,
    /// Percent at which `low_command` runs.
    pub low: u32,
    pub tooltip: bool,
    /// Run by `sh -c`; `None` for nothing.
    pub low_command: Option<String>,
    pub ac_connected_command: Option<String>,
    pub ac_disconnected_command: Option<String>,
    /// On a left click.
    pub command: Option<String>,
    /// Of the drawn battery; a glyph is as its font has it.
    pub orientation: Orientation,
}

/// Which way the drawn battery stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    /// Upright, with the cap on top, filled from the bottom.
    Vertical,
    /// On its side, with the cap on the right, filled from the left.
    Horizontal,
}

/// The menus of tray items.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub background: Option<Background>,
    /// Behind the entry under the pointer, in its hover colours.
    pub item_background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    pub font: Font,
    pub color: Color,
    /// Of entries that cannot be clicked, and of separators.
    pub disabled_color: Color,
    /// Milliseconds the pointer rests on an entry before its submenu opens.
    pub submenu_delay: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tray {
    pub background: Option<Background>,
    pub icon_background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    /// Between icons.
    pub spacing: u32,
    pub icon_size: u32,
    pub icon_asb: Asb,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tooltip {
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    pub font: Font,
    pub color: Color,
    /// Milliseconds before the first one is shown.
    pub show_delay: u32,
    /// Milliseconds before it goes once the pointer has left.
    pub hide_delay: u32,
}

/// What a mouse button or a notch of the wheel does to a task, by tint2's names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    None,
    Close,
    /// Show and focus.
    Toggle,
    Iconify,
    /// `iconify` the active window, `toggle` any other.
    ToggleIconify,
    MaximizeRestore,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Taskbar {
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    /// Between tasks.
    pub spacing: u32,
    pub task_size: u32,
    pub task_min_size: u32,
    /// From the left border of a task to its icon.
    pub task_padding: u32,
    pub task_background: Option<Background>,
    pub active_background: Option<Background>,
    pub minimized_background: Option<Background>,
    /// The box of the current workspace; `background` is the others and the flat list.
    pub current_background: Option<Background>,
    pub icon_asb: Asb,
    pub active_icon_asb: Asb,
    pub minimized_icon_asb: Asb,
    pub mouse_left: Action,
    pub mouse_middle: Action,
    pub mouse_right: Action,
    pub mouse_scroll_up: Action,
    pub mouse_scroll_down: Action,
}

/// The edge of the screen that a bar is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    /// Whether a bar on this edge runs from left to right.
    pub fn horizontal(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub position: Edge,
    /// The thickness of the bar, across it.
    pub size: u32,
    pub items: Vec<Item>,
    /// `[x, y]`
    pub padding: [u32; 2],
    pub spacing: u32,
    pub background: Option<Background>,
    /// The icon theme of all modules.
    pub icon_theme: String,
    /// Of symbolic icons on the bar; menus use their text colours.
    pub symbolic_icon_color: Color,
    /// Applied to an icon under the pointer, after the module's own adjustment.
    pub hover_icon_asb: Asb,
    pub pressed_icon_asb: Asb,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Launcher {
    /// Desktop entry files; a leading `~` is the home directory.
    pub apps: Vec<String>,
    pub icon_size: u32,
    pub background: Option<Background>,
    pub icon_background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    /// Between icons.
    pub spacing: u32,
    pub icon_asb: Asb,
    /// Put before the command of an entry with `Terminal=true`.
    pub terminal: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    /// Between lines.
    pub spacing: u32,
    pub color: Color,
    /// What a left click does.
    pub command: ClockClick,
    /// What a middle click does, and a right one.
    pub middle_command: ClockClick,
    pub right_command: ClockClick,
    /// The format of its tooltip; empty for none.
    pub tooltip: String,
    /// Of the tooltip; `None` is the system's zone, as everywhere.
    pub tooltip_zone: Option<TimeZone>,
    /// The names that `%a %A %b %B` show; `None` leaves them as `strftime` says them.
    pub names: Option<Box<Names>>,
    /// What vertical bars show.
    pub lines: Vec<Line>,
    /// What horizontal bars show.
    pub horizontal_lines: Vec<Line>,
}

impl Clock {
    /// The lines of a bar on `edge`.
    pub fn lines_for(&self, edge: Edge) -> &[Line] {
        if edge.horizontal() {
            &self.horizontal_lines
        } else {
            &self.lines
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClockClick {
    /// Opens the built-in calendar with that many months.
    Calendar(Months),
    /// Run by `sh -c`.
    Run(String),
    Nothing,
}

/// How the weekdays are written over a calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weekdays {
    Short,
    Single,
    Long,
    None,
}

/// A further clock below the calendar's month.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldClock {
    pub label: String,
    pub zone: Option<TimeZone>,
    /// A `strftime` format.
    pub format: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Calendar {
    pub background: Option<Background>,
    /// `[x, y]`, inside the border.
    pub padding: [u32; 2],
    pub font: Font,
    pub header_font: Font,
    pub weekday_font: Font,
    pub color: Color,
    /// Of the days of the neighbouring months.
    pub dimmed_color: Color,
    pub weekend_color: Color,
    pub week_color: Color,
    pub weekend: Vec<Weekday>,
    /// Behind the title and the arrows.
    pub header_background: Option<Background>,
    /// Behind the weekday names and the week numbers.
    pub label_background: Option<Background>,
    pub today_background: Option<Background>,
    /// Behind what the pointer is on.
    pub hover_background: Option<Background>,
    pub grid: bool,
    pub grid_color: Color,
    /// `None` for no column of week numbers.
    pub week_numbers: Option<Numbering>,
    /// `None` for the locale's.
    pub first_weekday: Option<Weekday>,
    pub weekdays: Weekdays,
    /// Of a clicked day, for the clipboard.
    pub date_format: String,
    /// `None` for those of the system's locale.
    pub names: Option<Box<Names>>,
    pub zone: Option<TimeZone>,
    pub clocks: Vec<WorldClock>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// A `strftime` format.
    pub format: String,
    pub font: Font,
    pub zone: Option<TimeZone>,
    /// The font follows the bar: a vertical one makes the line fit across it.
    pub fit: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    pub family: String,
    /// In points.
    pub size: f32,
}

impl Config {
    /// The first section that is about the monitor of this connector and description.
    pub fn monitor_for(&self, name: &str, description: &str) -> Option<usize> {
        self.monitors
            .iter()
            .position(|m| m.matches(name, description))
    }

    /// The general panel and those of the monitors.
    pub fn panels(&self) -> impl Iterator<Item = &Panel> {
        let own = self.monitors.iter().filter_map(|m| m.panel.as_ref());
        std::iter::once(&self.panel).chain(own)
    }

    /// The items that `panel` shows, in its order, with the members of a group in its place,
    /// each with that group. The place in this list is what names an item of a bar.
    pub fn placed<'a>(
        &'a self,
        panel: &'a Panel,
    ) -> impl Iterator<Item = (Item, Option<&'a Group>)> {
        panel.items.iter().flat_map(|item| {
            let group = match item {
                Item::Group(n) => self.groups.get(*n),
                _ => None,
            };
            let own = (!matches!(item, Item::Group(_))).then_some((*item, None));
            let members = group.into_iter();
            let members = members.flat_map(|g| g.items.iter().map(move |i| (*i, Some(g))));
            own.into_iter().chain(members)
        })
    }

    /// [`Self::placed`] without the groups.
    pub fn leaves<'a>(&'a self, panel: &'a Panel) -> impl Iterator<Item = Item> + 'a {
        self.placed(panel).map(|(item, _)| item)
    }

    /// Whether some bar shows `item`, in a group or not.
    pub fn shows(&self, item: Item) -> bool {
        self.panels().any(|p| self.leaves(p).any(|i| i == item))
    }

    /// The configuration as the bar of the section `monitor` sees it: with its panel.
    pub fn for_monitor(&self, monitor: usize) -> Self {
        let section = self.monitors.get(monitor);
        let sized = section.and_then(|m| m.sized.as_deref());
        let mut config = sized.unwrap_or(self).clone();
        if let Some(panel) = section.and_then(|m| m.panel.clone()) {
            config.panel = panel;
        }
        config
    }

    /// Whether the on-screen display appears for `what`.
    pub fn osd_shows(&self, what: OsdShow) -> bool {
        self.osd.show.contains(&what)
    }
}

#[cfg(test)]
mod tests {
    use crate::config::{Config, Edge, Item};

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
}
