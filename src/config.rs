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
use serde::de::{Deserializer, Error as _};
use toml::Spanned;

use crate::asb::Asb;
use crate::calendar::{Months, Numbering};
use crate::locale::Names;
use crate::script;
use crate::sizes::Sizes;
use crate::style::{Background, Color, Paint};
use crate::theme::{self, ColorRef, Fault, Palette, Places, Theme};

/// No configuration needs more than this.
const MAX_FILE: u64 = 1 << 20;

/// More further clocks than this do not fit under a month.
const MAX_CLOCKS: usize = 8;

/// What refers to buttons in `panel.items` and `launcher.apps` begins with.
pub const BUTTON: &str = "button:";
/// What refers to a script in `panel.items` begins with.
pub const SCRIPT: &str = "script:";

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
}

/// The names of the items in the file.
const ITEMS: [(&str, Item); 12] = [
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
    sized: Option<Box<Config>>,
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

/// A font as the file gives it. Without a size it takes that of its place, which on the bar
/// follows `panel.size`.
#[derive(Clone, Debug, PartialEq)]
struct FontSpec {
    family: String,
    size: Option<f32>,
}

impl FontSpec {
    /// Parses `"Family Name"` or `"Family Name 8"`: a last word that is a number is the size.
    fn parse(text: &str) -> Result<Self, String> {
        let invalid = || {
            format!(
                "invalid font {text:?}: expected \"Family Name\" or \"Family Name SIZE\", \
                 SIZE from 1 to 200"
            )
        };
        let text = text.trim();
        let (family, last) = text.rsplit_once(' ').unwrap_or(("", text));
        let (family, size) = match last.parse::<f32>() {
            Ok(size) if (1.0..=200.0).contains(&size) => (family.trim(), Some(size)),
            Ok(_) => return Err(invalid()),
            Err(_) => (text, None),
        };
        if family.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            family: family.to_owned(),
            size,
        })
    }

    /// Puts what it says into `font`.
    fn set(self, font: &mut Font) {
        font.family = self.family;
        font.size = self.size.unwrap_or(font.size);
    }

    fn or_points(self, points: f32) -> Font {
        Font {
            family: self.family,
            size: self.size.unwrap_or(points),
        }
    }
}

/// The largest glyph of a mute button of the volume panel.
const PANEL_POINTS: f32 = 16.0;

/// The backgrounds of the reference tint2 setup, in the colours of `palette`.
fn builtin_backgrounds(palette: &Palette) -> BTreeMap<String, Background> {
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
        border_width: 1,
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
                border_width: 1,
                normal: step(0, 0),
                hover: step(30, 30),
                pressed: step(70, 70),
            },
        ),
        (
            "cell",
            Background {
                border_width: 1,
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
        let mono = |points| Font {
            family: "monospace".to_owned(),
            size: points,
        };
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
            monitors: Vec::new(),
            panel: Panel {
                position: Edge::Left,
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
    fn set_default_backgrounds(&mut self, named: &BTreeMap<String, Background>) {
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

// The file as written. Every key is optional.

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    language: Option<Spanned<String>>,
    theme: Option<Spanned<String>>,
    accent: Option<Spanned<ColorRef>>,
    palette: BTreeMap<String, Spanned<ColorRef>>,
    panel: FilePanel,
    clock: FileClock,
    calendar: FileCalendar,
    launcher: FileLauncher,
    taskbar: FileTaskbar,
    tooltip: FileTooltip,
    tray: FileTray,
    menu: FileMenu,
    app_menu: FileAppMenu,
    battery: FileBattery,
    volume: FileVolume,
    microphone_in_use: FileMicrophone,
    brightness: FileBrightness,
    keep_awake: FileKeepAwake,
    keyboard_layout: FileKeyboardLayout,
    media: FileMedia,
    osd: FileOsd,
    workspaces: FileIndicator,
    button: BTreeMap<String, Spanned<FileButton>>,
    script: BTreeMap<String, Spanned<FileScript>>,
    background: BTreeMap<String, FileBackground>,
    monitor: Vec<Spanned<FileMonitor>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileMonitor {
    name: Option<String>,
    description: Option<String>,
    bar: Option<bool>,
    position: Option<Edge>,
    size: Option<Bounded<1, 1000>>,
    items: Option<Vec<Spanned<String>>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileBattery {
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    icons: Option<Spanned<Vec<Glyph>>>,
    charging_icon: Option<Glyph>,
    plugged_icon: Option<Glyph>,
    orientation: Option<Orientation>,
    color: Option<Spanned<ColorRef>>,
    sign_color: Option<Spanned<ColorRef>>,
    warning_color: Option<Spanned<ColorRef>>,
    critical_color: Option<Spanned<ColorRef>>,
    warning: Option<Bounded<0, 100>>,
    critical: Option<Bounded<0, 100>>,
    low: Option<Bounded<0, 100>>,
    tooltip: Option<bool>,
    low_command: Option<String>,
    ac_connected_command: Option<String>,
    ac_disconnected_command: Option<String>,
    command: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileButton {
    icon: Option<String>,
    glyph: Option<Glyph>,
    font: Option<FontSpec>,
    color: Option<Spanned<ColorRef>>,
    command: Option<String>,
    menu: Option<FileButtonMenu>,
    middle_command: Option<String>,
    right_command: Option<String>,
    scroll_up_command: Option<String>,
    scroll_down_command: Option<String>,
    tooltip: Option<String>,
}

/// The menus that a button can open.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FileButtonMenu {
    Apps,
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

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileScript {
    exec: Option<String>,
    translations: Option<String>,
    interval: Option<Bounded<0, 86400>>,
    timeout: Option<Bounded<1, 3600>>,
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    color: Option<Spanned<ColorRef>>,
    icon: Option<String>,
    icon_size: Option<Bounded<1, 256>>,
    glyph: Option<Glyph>,
    glyphs: Option<Spanned<Vec<Glyph>>>,
    glyph_font: Option<FontSpec>,
    max_lines: Option<Bounded<1, 8>>,
    max_length: Option<Bounded<1, 256>>,
    tooltip: Option<String>,
    states: BTreeMap<String, Spanned<ColorRef>>,
    command: Option<String>,
    middle_command: Option<String>,
    right_command: Option<String>,
    scroll_up_command: Option<String>,
    scroll_down_command: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileVolume {
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    icons: Option<Spanned<Vec<Glyph>>>,
    muted_icon: Option<Glyph>,
    bluetooth_icon: Option<Glyph>,
    color: Option<Spanned<ColorRef>>,
    muted_color: Option<Spanned<ColorRef>>,
    step: Option<Bounded<1, 100>>,
    max: Option<Bounded<1, 150>>,
    tooltip: Option<bool>,
    percentage: Option<bool>,
    percentage_font: Option<FontSpec>,
    command: Option<String>,
    mixer_command: Option<String>,
    slider_color: Option<Spanned<ColorRef>>,
    track_color: Option<Spanned<ColorRef>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileMicrophone {
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    icon: Option<Glyph>,
    muted_icon: Option<Glyph>,
    color: Option<Spanned<ColorRef>>,
    muted_color: Option<Spanned<ColorRef>>,
    tooltip: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileBrightness {
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    icons: Option<Spanned<Vec<Glyph>>>,
    color: Option<Spanned<ColorRef>>,
    step: Option<Bounded<1, 100>>,
    min: Option<Bounded<1, 100>>,
    tooltip: Option<bool>,
    percentage: Option<bool>,
    percentage_font: Option<FontSpec>,
    device: Option<String>,
    command: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileKeepAwake {
    background: Option<Spanned<String>>,
    active_background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    icon: Option<Glyph>,
    active_icon: Option<Glyph>,
    color: Option<Spanned<ColorRef>>,
    active_color: Option<Spanned<ColorRef>>,
    tooltip: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileKeyboardLayout {
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    color: Option<Spanned<ColorRef>>,
    tooltip: Option<bool>,
    names: BTreeMap<String, Glyph>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileMedia {
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    glyph_font: Option<FontSpec>,
    color: Option<Spanned<ColorRef>>,
    paused_color: Option<Spanned<ColorRef>>,
    playing_icon: Option<Glyph>,
    paused_icon: Option<Glyph>,
    max_length: Option<Bounded<1, 256>>,
    tooltip: Option<bool>,
    exclude: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileOsd {
    show: Option<Vec<OsdShow>>,
    position: Option<OsdPosition>,
    margin: Option<Bounded<0, 4000>>,
    monitor: Option<String>,
    timeout: Option<Bounded<100, 60000>>,
    size: Option<[Bounded<20, 2000>; 2]>,
    font: Option<FontSpec>,
    background: Option<Spanned<String>>,
    color: Option<Spanned<ColorRef>>,
    muted_color: Option<Spanned<ColorRef>>,
    bar_color: Option<Spanned<ColorRef>>,
    track_color: Option<Spanned<ColorRef>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileMenu {
    background: Option<Spanned<String>>,
    item_background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    color: Option<Spanned<ColorRef>>,
    disabled_color: Option<Spanned<ColorRef>>,
    submenu_delay: Option<Bounded<0, 5000>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileAppMenu {
    width: Option<Bounded<160, 800>>,
    lock_command: Option<String>,
    logout_command: Option<String>,
    suspend_command: Option<String>,
    restart_command: Option<String>,
    shutdown_command: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileIndicator {
    background: Option<Spanned<String>>,
    cell_background: Option<Spanned<String>>,
    current_background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    spacing: Option<Bounded<0, 1000>>,
    cell_size: Option<[Bounded<1, 1000>; 2]>,
    rows: Option<Bounded<0, 64>>,
    columns: Option<Spanned<Bounded<0, 64>>>,
    label: Option<Label>,
    font: Option<FontSpec>,
    color: Option<Spanned<ColorRef>>,
    tooltip: Option<bool>,
    mark_occupied: Option<bool>,
    mark_color: Option<Spanned<ColorRef>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileTray {
    background: Option<Spanned<String>>,
    icon_background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    spacing: Option<Bounded<0, 1000>>,
    icon_size: Option<Bounded<1, 256>>,
    icon_asb: Option<Asb>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileTooltip {
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    color: Option<Spanned<ColorRef>>,
    show_delay: Option<Bounded<0, 60000>>,
    hide_delay: Option<Bounded<0, 60000>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FilePanel {
    position: Option<Edge>,
    size: Option<Bounded<1, 1000>>,
    /// The old name of `size`.
    width: Option<Spanned<Bounded<1, 1000>>>,
    items: Option<Vec<Spanned<String>>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    spacing: Option<Bounded<0, 1000>>,
    background: Option<Spanned<String>>,
    icon_theme: Option<String>,
    symbolic_icon_color: Option<Spanned<ColorRef>>,
    hover_icon_asb: Option<Asb>,
    pressed_icon_asb: Option<Asb>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileLauncher {
    apps: Option<Vec<Spanned<String>>>,
    icon_size: Option<Bounded<1, 256>>,
    background: Option<Spanned<String>>,
    icon_background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    spacing: Option<Bounded<0, 1000>>,
    icon_asb: Option<Asb>,
    terminal: Option<Spanned<Vec<String>>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileTaskbar {
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    spacing: Option<Bounded<0, 1000>>,
    task_size: Option<Bounded<1, 256>>,
    task_min_size: Option<Bounded<1, 256>>,
    task_padding: Option<Bounded<0, 1000>>,
    task_background: Option<Spanned<String>>,
    active_background: Option<Spanned<String>>,
    minimized_background: Option<Spanned<String>>,
    current_background: Option<Spanned<String>>,
    icon_asb: Option<Asb>,
    active_icon_asb: Option<Asb>,
    minimized_icon_asb: Option<Asb>,
    mouse_left: Option<Action>,
    mouse_middle: Option<Action>,
    mouse_right: Option<Action>,
    mouse_scroll_up: Option<Action>,
    mouse_scroll_down: Option<Action>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileClock {
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    spacing: Option<Bounded<0, 1000>>,
    color: Option<Spanned<ColorRef>>,
    command: Option<Spanned<String>>,
    middle_command: Option<Spanned<String>>,
    right_command: Option<Spanned<String>>,
    tooltip: Option<Format>,
    timezone: Option<Spanned<String>>,
    tooltip_timezone: Option<Spanned<String>>,
    locale: Option<Spanned<String>>,
    lines: Option<Spanned<Vec<FileLine>>>,
    horizontal_lines: Option<Spanned<Vec<FileLine>>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileLine {
    format: Format,
    font: FontSpec,
    timezone: Option<Spanned<String>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileCalendar {
    background: Option<Spanned<String>>,
    padding: Option<[Bounded<0, 1000>; 2]>,
    font: Option<FontSpec>,
    header_font: Option<FontSpec>,
    weekday_font: Option<FontSpec>,
    color: Option<Spanned<ColorRef>>,
    dimmed_color: Option<Spanned<ColorRef>>,
    weekend_color: Option<Spanned<ColorRef>>,
    week_color: Option<Spanned<ColorRef>>,
    weekend: Option<Vec<Day>>,
    header_background: Option<Spanned<String>>,
    label_background: Option<Spanned<String>>,
    today_background: Option<Spanned<String>>,
    hover_background: Option<Spanned<String>>,
    grid: Option<bool>,
    grid_color: Option<Spanned<ColorRef>>,
    week_numbers: Option<WeekNumbers>,
    first_weekday: Option<FirstWeekday>,
    weekdays: Option<Weekdays>,
    date_format: Option<Format>,
    locale: Option<Spanned<String>>,
    timezone: Option<Spanned<String>>,
    clocks: Option<Spanned<Vec<FileWorldClock>>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileWorldClock {
    #[serde(default)]
    label: String,
    timezone: Option<Spanned<String>>,
    format: Option<Format>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Day {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl From<Day> for Weekday {
    fn from(day: Day) -> Self {
        match day {
            Day::Monday => Self::Monday,
            Day::Tuesday => Self::Tuesday,
            Day::Wednesday => Self::Wednesday,
            Day::Thursday => Self::Thursday,
            Day::Friday => Self::Friday,
            Day::Saturday => Self::Saturday,
            Day::Sunday => Self::Sunday,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FirstWeekday {
    Auto,
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl From<FirstWeekday> for Option<Weekday> {
    fn from(day: FirstWeekday) -> Self {
        Some(match day {
            FirstWeekday::Auto => return None,
            FirstWeekday::Monday => Weekday::Monday,
            FirstWeekday::Tuesday => Weekday::Tuesday,
            FirstWeekday::Wednesday => Weekday::Wednesday,
            FirstWeekday::Thursday => Weekday::Thursday,
            FirstWeekday::Friday => Weekday::Friday,
            FirstWeekday::Saturday => Weekday::Saturday,
            FirstWeekday::Sunday => Weekday::Sunday,
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum WeekNumbers {
    Off,
    Iso,
    Us,
    FirstFullWeek,
}

impl From<WeekNumbers> for Option<Numbering> {
    fn from(numbers: WeekNumbers) -> Self {
        match numbers {
            WeekNumbers::Off => None,
            WeekNumbers::Iso => Some(Numbering::Iso),
            WeekNumbers::Us => Some(Numbering::Us),
            WeekNumbers::FirstFullWeek => Some(Numbering::FirstFullWeek),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileBackground {
    fill: Option<Spanned<ColorRef>>,
    border: Option<Spanned<ColorRef>>,
    border_width: Option<Bounded<0, 100>>,
    hover: FilePaint,
    pressed: FilePaint,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FilePaint {
    fill: Option<Spanned<ColorRef>>,
    border: Option<Spanned<ColorRef>>,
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

/// An integer within `MIN..=MAX`.
#[derive(Clone, Copy)]
struct Bounded<const MIN: u32, const MAX: u32>(u32);

impl<'de, const MIN: u32, const MAX: u32> Deserialize<'de> for Bounded<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = i64::deserialize(deserializer)?;
        u32::try_from(value)
            .ok()
            .filter(|v| (MIN..=MAX).contains(v))
            .map(Self)
            .ok_or_else(|| D::Error::custom(format!("{value} is not within {MIN} to {MAX}")))
    }
}

impl<'de> Deserialize<'de> for ColorRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl<'de> Deserialize<'de> for FontSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl<'de> Deserialize<'de> for Asb {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let [alpha, saturation, brightness] = <[i64; 3]>::deserialize(deserializer)?;
        let within = |value: i64, low: i64| {
            if (low..=100).contains(&value) {
                Ok(value)
            } else {
                Err(D::Error::custom(format!(
                    "{value} is not within {low} to 100"
                )))
            }
        };
        Ok(Self::new(
            within(alpha, 0)? as u8,
            within(saturation, -100)? as i8,
            within(brightness, -100)? as i8,
        ))
    }
}

/// A character or a few, drawn as an icon.
struct Glyph(String);

impl<'de> Deserialize<'de> for Glyph {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let glyph = String::deserialize(deserializer)?;
        if glyph.chars().count() > 8 || glyph.chars().any(char::is_control) {
            return Err(D::Error::custom(format!(
                "invalid glyph {glyph:?}: expected at most 8 characters"
            )));
        }
        Ok(Self(glyph))
    }
}

/// A `strftime` format that can format a time.
struct Format(String);

impl<'de> Deserialize<'de> for Format {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let format = String::deserialize(deserializer)?;
        let sample = jiff::Timestamp::UNIX_EPOCH.to_zoned_datetime(jiff::tz::TimeZone::UTC);
        jiff::fmt::strtime::format(&format, &sample)
            .map_err(|e| D::Error::custom(format!("invalid time format {format:?}: {e}")))?;
        Ok(Self(format))
    }
}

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

    /// Whether some bar shows `item`.
    pub fn shows(&self, item: Item) -> bool {
        self.panels().any(|p| p.items.contains(&item))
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
