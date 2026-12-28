//! Globals, outputs, seats and their events, and the bars they lead to.

use std::cell::RefCell;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_data_device::WlDataDevice, wl_keyboard, wl_output,
    wl_pointer, wl_region, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_cursor::CursorTheme;
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;
use wayland_protocols::xdg::shell::client::{
    xdg_popup::{self, XdgPopup},
    xdg_positioner::XdgPositioner,
    xdg_surface::{self, XdgSurface},
    xdg_wm_base::{self, XdgWmBase},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::ZwlrLayerShellV1,
    zwlr_layer_surface_v1::{self, ZwlrLayerSurfaceV1},
};
use zruntime::{Runtime, Shared};

mod appmenu;
mod battery;
mod buttons;
mod calendar;
mod keyboard;
mod layouts;
mod media;
mod menu;
mod mistakes;
mod osd;
mod power;
mod reload;
mod script_panel;
mod script_words;
mod scripts;
mod tooltips;
mod tray;
mod volume;
mod volume_panel;

use self::appmenu::AppMenuState;
use self::battery::BatteryState;
use self::calendar::CalendarState;
use self::keyboard::Repeat;
use self::layouts::LayoutState;
use self::media::MediaState;
use self::menu::Menus;
use self::mistakes::MistakesState;
use self::osd::OsdState;
use self::power::{BrightnessState, KeepAwakeState};
use self::reload::{Source, Trouble};
use self::script_panel::ScriptPanelState;
use self::script_words::ScriptWords;
use self::tooltips::Tooltips;
use self::tray::TrayState;
use self::volume::VolumeState;
use self::volume_panel::PanelState;
use super::activation::{Activation, Click};
use super::bar::Bar;
use super::popup::Popup;
use super::toplevels::Toplevels;
use super::workspaces::ExtWorkspaces;
use crate::apps::Apps;
use crate::clock::{self, Zone};
use crate::config::{self, Action, ButtonFace, ClockClick, Config, Font, Group, Item, OsdShow};
use crate::desktop::Entry;
use crate::i18n::Words;
use crate::icons::Icons;
use crate::indicator::{self, Asked};
use crate::ipc::client::{Client, Step, Timing, Update, Wants};
use crate::launcher;
use crate::layout::{self, Advances, Content, Face, ItemId, Mark, Part, SIGN};
use crate::paint::UNSCALED;
use crate::placement::{self, Placement, Stamp, TaskBox};
use crate::pointer::{Pointer, Scroll};
use crate::script::Scripts;
use crate::spawn::Children;
use crate::style::Background;
use crate::text::{LineMetrics, Text};
use crate::timer::{Alarm, Watch};
use crate::windows::{Task, TaskState, Windows};
use crate::workspaces::Workspaces;
use crate::{Error, event_loop, sizes};

/// Linux's codes of the mouse buttons.
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;
/// A compositor that keeps closing a bar's surface is left alone after this many times.
const MAX_CLOSES: u32 = 3;
/// Larger than any output; configured sizes are not believed beyond this.
const MAX_LENGTH: u32 = 16384;

/// Why a `wl_display.sync` was sent.
pub enum Sync {
    /// All globals have been announced.
    Start,
    /// Recreate the closed bar of this output, unless it has gone in the meantime.
    Recreate(u32),
    /// The compositor has seen a bar ask for the keyboard: popups may take their grab.
    Grab,
}

/// What a cell of the launcher stands for.
enum Cell {
    App(Entry),
    Button(String),
}

/// The launcher's cells, and what they and the boxes of buttons show.
struct Entries {
    launcher: Vec<Cell>,
    /// As the general configuration draws them, then as each `[[monitor]]` section's does.
    drawn: Vec<Drawn>,
}

/// The faces of the launcher's cells and of the boxes, in the sizes of one configuration.
struct Drawn {
    faces: Vec<Face>,
    boxes: Vec<Vec<Face>>,
}

/// The language of the configuration, or else of the session.
fn words(config: &Config) -> Words {
    Words::choose(&config.language, |name| std::env::var(name).ok())
}

impl Entries {
    fn load(config: &Config, sections: &[Config], locale: &str, text: &mut Text) -> Self {
        let mut launcher = Vec::new();
        if config.shows(Item::Launcher) {
            for app in &config.launcher.apps {
                match app.strip_prefix(config::BUTTON) {
                    Some(list) => launcher.extend(
                        list.split(',')
                            .map(|name| Cell::Button(name.trim().to_owned())),
                    ),
                    // One that cannot be used is reported and left out.
                    None => launcher.extend(
                        launcher::load(std::slice::from_ref(app), locale)
                            .into_iter()
                            .map(Cell::App),
                    ),
                }
            }
        }
        let drawn = std::iter::once(config)
            .chain(sections)
            .map(|config| Drawn::new(&launcher, config, text))
            .collect();
        Self { launcher, drawn }
    }
}

impl Drawn {
    fn new(launcher: &[Cell], config: &Config, text: &mut Text) -> Self {
        let mut button = |name: &str| match config.buttons.get(name).map(|b| &b.face) {
            Some(ButtonFace::Glyph {
                text: glyph,
                font,
                color,
            }) => Face::Glyph {
                text: glyph.clone(),
                font: font.clone(),
                color: *color,
                metrics: text.line_metrics(font),
            },
            Some(ButtonFace::Icon(name)) => Face::Icon(name.as_str().into()),
            None => Face::Icon("".into()),
        };
        let faces = launcher
            .iter()
            .map(|cell| match cell {
                Cell::App(e) => Face::Icon(e.icon.as_deref().unwrap_or_default().into()),
                Cell::Button(name) => button(name),
            })
            .collect();
        let boxes = config
            .button_boxes
            .iter()
            .map(|names| names.iter().map(|name| button(name)).collect())
            .collect();
        Self { faces, boxes }
    }
}

struct Output {
    /// The name of the global.
    name: u32,
    /// The connector's name and the monitor's description, which `[[monitor]]` sections name.
    connector: String,
    description: String,
    /// The first description of the output is complete.
    described: bool,
    proxy: wl_output::WlOutput,
    scale: u32,
    /// The pixels of the current mode, unturned.
    mode: Option<(i32, i32)>,
    /// The transform turns the output by a quarter or three.
    turned: bool,
    bar: Option<Bar>,
    closes: u32,
    /// Closed, and not to be recreated yet.
    closed: bool,
}

/// The height assumed of an output that has said no mode.
pub(super) const FALLBACK_HEIGHT: i32 = 600;
/// And its size, for popups that need its width too.
pub(super) const FALLBACK_OUTPUT: (i32, i32) = (1024, FALLBACK_HEIGHT);

/// The size of an output in logical pixels, from its mode and the scale of its bar.
fn output_size(output: &Output) -> Option<(i32, i32)> {
    let (width, height) = output.mode?;
    let (width, height) = if output.turned {
        (height, width)
    } else {
        (width, height)
    };
    let scale = output
        .bar
        .as_ref()
        .map_or(output.scale.saturating_mul(UNSCALED), |b| {
            b.scale(output.scale)
        });
    // Modes are bounded, so none of this overflows.
    let logical = |side: i32| side * UNSCALED as i32 / scale.max(1) as i32;
    Some((logical(width), logical(height)))
}

impl Drop for Output {
    fn drop(&mut self) {
        self.bar = None;
        if self.proxy.version() >= 3 {
            self.proxy.release();
        }
    }
}

struct Seat {
    name: u32,
    proxy: wl_seat::WlSeat,
    pointer: Option<(wl_pointer::WlPointer, Option<WpCursorShapeDeviceV1>)>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    /// For the clipboard; made when something is first copied.
    data_device: Option<WlDataDevice>,
}

impl Seat {
    fn drop_data_device(&mut self) {
        if let Some(device) = self.data_device.take()
            && device.version() >= 2
        {
            device.release();
        }
    }

    fn drop_keyboard(&mut self) {
        if let Some(keyboard) = self.keyboard.take()
            && keyboard.version() >= 3
        {
            keyboard.release();
        }
    }

    fn drop_pointer(&mut self) {
        if let Some((pointer, device)) = self.pointer.take() {
            if let Some(device) = device {
                device.destroy();
            }
            if pointer.version() >= 3 {
                pointer.release();
            }
        }
    }
}

#[derive(Default)]
struct Globals {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layer_shell: Option<ZwlrLayerShellV1>,
    viewporter: Option<WpViewporter>,
    idle_inhibit: Option<ZwpIdleInhibitManagerV1>,
    fractional: Option<WpFractionalScaleManagerV1>,
    cursor_shape: Option<WpCursorShapeManagerV1>,
    /// For popups; without it there are no tooltips.
    wm_base: Option<XdgWmBase>,
    /// What is bound only while some module wants it: name and version of each.
    registry: Option<wl_registry::WlRegistry>,
    toplevels: Option<(u32, u32)>,
    workspaces: Option<(u32, u32)>,
}

/// Cursor images, for compositors without `wp_cursor_shape_v1`.
struct Cursor {
    scale: u32,
    theme: CursorTheme,
    surface: wl_surface::WlSurface,
}

/// What a padding and a border take from each side across a vertical bar.
fn inset(padding: u32, background: Option<Background>) -> i32 {
    (padding + background.map_or(0, |b| b.border_width)) as i32
}

/// The same for what is in an item with these, which in a group has the group's in place of its
/// own box.
fn within(group: Option<&Group>, padding: [u32; 2], background: Option<Background>) -> i32 {
    match group {
        Some(group) => inset(group.padding[0], group.background) + inset(padding[0], None),
        None => inset(padding[0], background),
    }
}

/// Whether the workspace indicator is shown and marks the workspaces with windows.
fn marks(config: &Config) -> bool {
    config.workspaces.mark_occupied && config.shows(Item::Workspaces)
}

/// What the IPC is for, and what its loss means; `None` if it is not wanted. It says which window
/// is on which workspace, for the taskbar or the marks, and the keyboard's layout.
fn ipc_use(config: &Config) -> Option<(Wants, &'static str)> {
    let layouts = config.shows(Item::KeyboardLayout) || config.osd_shows(OsdShow::KeyboardLayout);
    let loss = if config.shows(Item::Taskbar) {
        Some("showing one list of windows")
    } else {
        marks(config).then_some("not marking workspaces")
    };
    let wants = Wants {
        windows: loss.is_some(),
        layouts,
    };
    loss.or(layouts.then_some("not showing the keyboard layout"))
        .map(|loss| (wants, loss))
}

fn ipc_client(runtime: &Runtime<Shared>, config: &Config) -> Client {
    let used = ipc_use(config);
    let socket = std::env::var_os("LABWC_IPC_SOCK")
        .filter(|path| !path.is_empty() && used.is_some())
        .map(PathBuf::from);
    let none = Wants {
        windows: false,
        layouts: false,
    };
    let (wants, loss) = used.unwrap_or((none, ""));
    let mut client = Client::wanting(runtime, socket, Timing::default(), loss, wants);
    client.report_switches(config.osd_shows(OsdShow::KeyboardLayout));
    client
}

/// The clock's step in vertical and in horizontal bars.
fn steps(config: &Config) -> [i64; 2] {
    [&config.clock.lines, &config.clock.horizontal_lines].map(|lines| clock::step(lines))
}

fn sections(config: &Config) -> Vec<Config> {
    (0..config.monitors.len())
        .map(|i| config.for_monitor(i))
        .collect()
}

pub struct App {
    config: Config,
    /// The configuration as the bars of each `[[monitor]]` section see it.
    sections: Vec<Config>,
    source: Source,
    /// What the sign says while the file is wrong.
    trouble: Option<Trouble>,
    zone: Zone,
    time_zone: TimeZone,
    zone_watch: Option<Watch>,
    alarm: Alarm,
    /// The alarm is set for the next tick of this many seconds.
    armed: Option<i64>,
    /// Seconds between changes of the clock in vertical and horizontal bars, and of its tooltip.
    steps: [i64; 2],
    tooltip_step: i64,
    tooltips: Tooltips,
    menus: Menus,
    app_menu: AppMenuState,
    repeat: Repeat,
    calendar: CalendarState,
    script_panel: ScriptPanelState,
    mistakes: MistakesState,
    runtime: Runtime<Shared>,
    text: Text,
    children: Rc<RefCell<Children>>,
    icons: Icons,
    /// Read when a bar is first drawn.
    entries: Option<Entries>,
    pub(super) activation: Activation,

    pub(super) windows: Windows,
    pub(super) toplevels: Toplevels,
    /// Which icon the windows of an application get.
    apps: Apps,
    /// What the taskbar shows, and the window that chooses its page. With `boxes`, one per
    /// workspace, those are shown instead.
    tasks: Vec<Task>,
    anchor: Option<u64>,
    boxes: Option<Vec<TaskBox>>,

    tray: TrayState,
    battery: BatteryState,
    media: MediaState,
    volume: VolumeState,
    panel: PanelState,
    brightness: BrightnessState,
    keep_awake: KeepAwakeState,
    osd: OsdState,
    /// The keyboard layout's item.
    keyboard: LayoutState,
    /// The commands of the `script:` items.
    scripts: Scripts,
    /// The bar's own words, and what scripts are told of them.
    words: Words,
    script_environment: Rc<Vec<(String, String)>>,
    /// That of the scripts with translations.
    script_words: ScriptWords,

    pub(super) workspaces: Workspaces,
    pub(super) ext: ExtWorkspaces,
    /// The cells of the workspace indicator, the switches it has asked for and its font.
    indicator: Vec<indicator::Cell>,
    asked: Asked,
    /// Which window is on which workspace.
    pub(super) ipc: Client,
    placement: Placement,

    connection: Option<Connection>,
    globals: Globals,
    /// The globals present at startup are known.
    ready: bool,
    outputs: Vec<Output>,
    seats: Vec<Seat>,
    next_bar: u32,
    cursor: Option<Cursor>,

    pointer: Pointer<(u32, ItemId)>,
    /// The bar under the pointer, and where on it.
    pointer_bar: Option<u32>,
    pointer_at: (f64, f64),
    scroll: Scroll<(u32, ItemId)>,

    /// Something shown may have changed.
    dirty: bool,
    fatal: Option<Error>,
}

impl App {
    pub fn new(
        runtime: &Runtime<Shared>,
        config: Config,
        explicit: Option<PathBuf>,
        children: Rc<RefCell<Children>>,
    ) -> io::Result<Self> {
        let zone = Zone::from_env();
        let words = words(&config);
        // Before reading the zone, so that no change is missed.
        let zone_watch = zone.file().and_then(|file| {
            Watch::new(runtime, file)
                .map_err(|e| eprintln!("specbar: cannot watch the time zone: {e}"))
                .ok()
        });
        let time_zone = zone.load();
        let tray = TrayState::new(&config);
        // Watched before it is read again, so that no change since it was loaded is missed.
        let mut source = Source::new(runtime, explicit);
        source.load();
        let script_words = ScriptWords::load(runtime, &config, &words, &source.directory());
        Ok(Self {
            script_words,
            sections: sections(&config),
            source,
            trouble: None,
            tray,
            battery: BatteryState::new(&config),
            media: MediaState::new(&config),
            volume: VolumeState::new(&config),
            panel: PanelState::default(),
            brightness: BrightnessState::new(&config),
            keep_awake: KeepAwakeState::default(),
            osd: OsdState::default(),
            keyboard: LayoutState::default(),
            scripts: Scripts::new(runtime, Rc::clone(&children)),
            script_environment: Rc::new(words.script_environment()),
            words,
            boxes: None,
            workspaces: Workspaces::default(),
            ext: ExtWorkspaces::default(),
            ipc: ipc_client(runtime, &config),
            indicator: Vec::new(),
            asked: Asked::default(),
            placement: Placement::default(),
            icons: Icons::new(&config.panel.icon_theme),
            entries: None,
            activation: Activation::new(runtime, Rc::clone(&children)),
            steps: steps(&config),
            tooltip_step: clock::step_of(&config.clock.tooltip),
            calendar: CalendarState::new(runtime),
            script_panel: ScriptPanelState::default(),
            mistakes: MistakesState::default(),
            tooltips: Tooltips::default(),
            menus: Menus::default(),
            app_menu: AppMenuState::default(),
            repeat: Repeat::default(),
            runtime: runtime.clone(),
            windows: Windows::default(),
            toplevels: Toplevels::default(),
            apps: Apps::from_env(),
            tasks: Vec::new(),
            anchor: None,
            pointer_at: (0.0, 0.0),
            scroll: Scroll::default(),
            config,
            zone,
            time_zone,
            zone_watch,
            alarm: Alarm::new(runtime)?,
            armed: None,
            text: Text::default(),
            children,
            connection: None,
            globals: Globals::default(),
            ready: false,
            outputs: Vec::new(),
            seats: Vec::new(),
            next_bar: 1,
            cursor: None,
            pointer: Pointer::default(),
            pointer_bar: None,
            dirty: false,
            fatal: None,
        })
    }

    /// Gives every output the bar that the configuration asks for: makes, moves and removes.
    fn arrange_bars(&mut self, queue: &QueueHandle<Self>) {
        let mut gone = Vec::new();
        for output in &mut self.outputs {
            // A section may be about it, which only its description says.
            if !output.described && !self.config.monitors.is_empty() {
                continue;
            }
            let section = self
                .config
                .monitor_for(&output.connector, &output.description);
            let panel = match section {
                Some(i) => self.config.monitors[i].panel.as_ref(),
                None => Some(&self.config.panel),
            };
            let Some(panel) = panel else {
                gone.extend(output.bar.as_ref().map(|b| (b.id, output.name)));
                continue;
            };
            let place = (panel.position, panel.size);
            if let Some(bar) = &mut output.bar {
                bar.section = section;
                bar.place(place);
                continue;
            }
            let (Some(compositor), Some(layer_shell)) =
                (&self.globals.compositor, &self.globals.layer_shell)
            else {
                continue;
            };
            if output.closed {
                continue;
            }
            let mut bar = Bar::new(
                self.next_bar,
                place,
                &output.proxy,
                compositor,
                layer_shell,
                self.globals.viewporter.as_ref(),
                self.globals.fractional.as_ref(),
                queue,
            );
            bar.section = section;
            output.bar = Some(bar);
            self.next_bar += 1;
        }
        for (bar, name) in gone {
            // Popups before the surface they hang on.
            if self.menus.on(bar) {
                self.close_menu();
            }
            if self.calendar.on(bar) {
                self.close_calendar();
            }
            if self.panel.on(bar) {
                self.close_volume_panel();
            }
            if self.script_panel.on(bar) {
                self.close_script_panel();
            }
            if self.mistakes.on(bar) {
                self.close_mistakes();
            }
            if let Some(output) = self.outputs.iter_mut().find(|o| o.name == name) {
                output.bar = None;
            }
        }
    }

    /// The configuration as the bar `bar` sees it.
    fn bar_config(&self, bar: u32) -> &Config {
        self.outputs
            .iter()
            .filter_map(|o| o.bar.as_ref())
            .find(|b| b.id == bar)
            .and_then(|b| self.sections.get(b.section?))
            .unwrap_or(&self.config)
    }

    /// The module that an item of a bar belongs to.
    fn item_of(&self, bar: u32, item: ItemId) -> Option<Item> {
        let config = self.bar_config(bar);
        config.leaves(&config.panel).nth(item.module)
    }

    fn draw_bars(&mut self, queue: &QueueHandle<Self>) {
        let Some(shm) = &self.globals.shm else {
            return;
        };
        if !self
            .outputs
            .iter()
            .any(|o| o.bar.as_ref().is_some_and(|b| b.size.is_some()))
        {
            return;
        }
        // No font is read if nothing shows text: the clock, or a count of hidden tasks.
        let shown = self.config.shows(Item::Clock) || self.config.shows(Item::Taskbar);
        // The configured glyph, unless no installed font has it.
        let mut mark = |glyph: &str, font, symbol| {
            if self.text.covers(glyph, font) {
                Mark::Glyph(glyph.to_owned())
            } else {
                Mark::Symbol(symbol)
            }
        };
        let battery = self
            .battery
            .shown(&self.config.battery)
            .map(|(glyph, symbol, color)| {
                let font = &self.config.battery.font;
                let mark = glyph.map_or(Mark::Symbol(symbol), |glyph| mark(glyph, font, symbol));
                (mark, color)
            });
        let volume = self.volume.shown().map(|(mut face, symbol)| {
            if let Mark::Glyph(glyph) = &face.mark {
                face.mark = mark(glyph, &self.config.volume.font, symbol);
            }
            face
        });
        let microphone = self.volume.microphone().map(|(mut face, symbol)| {
            if let Mark::Glyph(glyph) = &face.mark {
                face.mark = mark(glyph, &self.config.microphone_in_use.font, symbol);
            }
            face
        });
        let brightness = self
            .brightness
            .face(&self.config.brightness)
            .map(|mut face| {
                if let Mark::Glyph(glyph) = &face.mark {
                    face.mark = mark(
                        glyph,
                        &self.config.brightness.font,
                        crate::symbols::Symbol::Sun,
                    );
                }
                face
            });
        let on = self.keep_awake.on;
        // A button that the compositor could not honour is not shown.
        let keep_awake = self
            .globals
            .idle_inhibit
            .is_some()
            .then(|| {
                let table = &self.config.keep_awake;
                let mut face = power::keep_awake_face(table, on);
                if let Mark::Glyph(glyph) = &face.mark {
                    face.mark = mark(glyph, &table.font, crate::symbols::Symbol::Cup(on));
                }
                face
            })
            .filter(|_| self.config.shows(Item::KeepAwake));
        let keyboard_layout = self.keyboard.text(&self.config.keyboard_layout);
        let entries = self.entries.get_or_insert_with(|| {
            Entries::load(
                &self.config,
                &self.sections,
                self.words.desktop_locale(),
                &mut self.text,
            )
        });
        let now = Timestamp::now();
        for output in &mut self.outputs {
            let Some(bar) = &mut output.bar else {
                continue;
            };
            let Some(size) = bar.size else {
                continue;
            };
            let scale = bar.scale(output.scale);
            let horizontal = bar.edge.horizontal();
            let slot = bar.section.filter(|&i| i < self.sections.len());
            let config = slot.map_or(&self.config, |i| &self.sections[i]);
            let drawn = &entries.drawn[slot.map_or(0, |i| i + 1)];
            // A font is read only once there is something to draw with it.
            let text = &mut self.text;
            let mut one = |shown: bool, font| {
                if shown {
                    text.line_metrics(font)
                } else {
                    LineMetrics::default()
                }
            };
            let battery_metrics = one(battery.is_some(), &config.battery.font);
            let volume_metrics = [&config.volume.font, &config.volume.percentage_font]
                .map(|f| one(volume.is_some(), f));
            let microphone_metrics = [one(microphone.is_some(), &config.microphone_in_use.font); 2];
            let brightness_metrics = [&config.brightness.font, &config.brightness.percentage_font]
                .map(|f| one(brightness.is_some(), f));
            let keep_awake_metrics = [one(keep_awake.is_some(), &config.keep_awake.font); 2];
            let keyboard_layout_metrics =
                one(keyboard_layout.is_some(), &config.keyboard_layout.font);
            let workspace_metrics = one(!self.indicator.is_empty(), &config.workspaces.font);
            // The count of hidden tasks is in the font of the first line of `clock.lines`, on
            // every edge.
            let more_font = config.clock.lines.first().filter(|_| shown);
            let more_metrics =
                more_font.map_or_else(LineMetrics::default, |l| self.text.line_metrics(&l.font));
            let config_lines: &[_] = if shown {
                config.clock.lines_for(bar.edge)
            } else {
                &[]
            };
            let formatted = clock::lines(
                config_lines,
                now,
                &self.time_zone,
                self.config
                    .clock
                    .names
                    .as_deref()
                    .or(self.words.clock_names()),
            );
            // Across a vertical bar of another thickness, or in a group, which leaves less
            // room, what follows the bar is made to fit.
            let grouped = config
                .placed(&config.panel)
                .any(|(item, group)| item == Item::Clock && group.is_some());
            let narrowed = config.panel.size != sizes::REFERENCE || grouped;
            let room = (!horizontal && narrowed).then(|| {
                let panel = inset(config.panel.padding[0], config.panel.background);
                // The least, should the clock be on the bar more than once.
                let clock = config
                    .placed(&config.panel)
                    .filter(|(item, _)| *item == Item::Clock)
                    .map(|(_, group)| within(group, config.clock.padding, config.clock.background))
                    .max()
                    .unwrap_or(0);
                size.0 - 2 * (panel + clock)
            });
            let (lines, fonts): (Vec<String>, Vec<Font>) = formatted
                .into_iter()
                .zip(config_lines)
                .flat_map(|(words, line)| match room {
                    Some(room) if line.fit => {
                        sizes::fit(&words, &line.font, room, |words, font| {
                            self.text.advance(words, font, scale)
                        })
                    }
                    _ => vec![(words, line.font.clone())],
                })
                .unzip();
            let metrics: Vec<LineMetrics> =
                fonts.iter().map(|f| self.text.line_metrics(f)).collect();
            let mut advances = if horizontal {
                let text = &mut self.text;
                let mut advance = |line: &str, font| text.advance(line, font, scale);
                Advances {
                    clock: lines
                        .iter()
                        .zip(&fonts)
                        .map(|(text, font)| advance(text, font))
                        .max()
                        .unwrap_or(0),
                    battery: match &battery {
                        Some((Mark::Glyph(glyph), _)) => advance(glyph, &config.battery.font),
                        _ => 0,
                    },
                    volume: volume.as_ref().map_or([0; 2], |face| {
                        let table = &config.volume;
                        let glyph = match &face.mark {
                            Mark::Glyph(glyph) => advance(glyph, &table.font),
                            Mark::Symbol(_) => 0,
                        };
                        // Room for three digits, so that a change moves nothing.
                        let number = face.percentage.as_ref().map_or(0, |number| {
                            let font = &table.percentage_font;
                            advance(number, font).max(advance("100%", font))
                        });
                        [glyph, number]
                    }),
                    microphone: match microphone.as_ref().map(|face| &face.mark) {
                        Some(Mark::Glyph(glyph)) => {
                            [advance(glyph, &config.microphone_in_use.font), 0]
                        }
                        _ => [0; 2],
                    },
                    brightness: brightness.as_ref().map_or([0; 2], |face| {
                        let table = &config.brightness;
                        let glyph = match &face.mark {
                            Mark::Glyph(glyph) => advance(glyph, &table.font),
                            Mark::Symbol(_) => 0,
                        };
                        let number = face.percentage.as_ref().map_or(0, |number| {
                            let font = &table.percentage_font;
                            advance(number, font).max(advance("100%", font))
                        });
                        [glyph, number]
                    }),
                    keep_awake: match keep_awake.as_ref().map(|face| &face.mark) {
                        Some(Mark::Glyph(glyph)) => [advance(glyph, &config.keep_awake.font), 0],
                        _ => [0; 2],
                    },
                    keyboard_layout: keyboard_layout
                        .as_ref()
                        .map_or(0, |name| advance(name, &config.keyboard_layout.font)),
                    digit: more_font.map_or(0, |line| advance("0", &line.font)),
                    labels: Vec::new(),
                }
            } else {
                Advances::default()
            };
            let font = &config.workspaces.font;
            advances.labels = self
                .indicator
                .iter()
                .map(|cell| match cell.label.as_str() {
                    "" => 0,
                    label => self.text.advance(label, font, scale),
                })
                .collect();
            // What a vertical bar has across for a script's text.
            let across = (!horizontal).then(|| {
                let border = config.panel.background.map_or(0, |b| b.border_width);
                size.0 - 2 * (border + config.panel.padding[0]) as i32
            });
            let script_faces: Vec<_> = config
                .script_items
                .iter()
                .enumerate()
                .map(|(n, name)| {
                    let (_, group) = config
                        .placed(&config.panel)
                        .find(|(item, _)| *item == Item::Script(n))?;
                    let table = config.scripts.get(name)?;
                    let inset = within(group, table.padding, table.background);
                    let width = across.map(|across| (across - 2 * inset).max(0));
                    let state = self.scripts.state(name);
                    scripts::face(table, state, width, scale, &mut self.text)
                })
                .collect();
            let media_face = self.media.player().map(|player| {
                let table = &config.media;
                media::face(table, player, horizontal, scale, &mut self.text)
            });
            let content = Content {
                media: media_face.as_ref(),
                scripts: &script_faces,
                edge: bar.edge,
                advances,
                battery: battery.clone(),
                battery_metrics,
                volume: volume.as_ref(),
                volume_metrics,
                microphone: microphone.as_ref(),
                microphone_metrics,
                brightness: brightness.as_ref(),
                brightness_metrics,
                keep_awake: keep_awake.as_ref().map(|face| (face, on)),
                keep_awake_metrics,
                keyboard_layout: keyboard_layout.as_deref(),
                keyboard_layout_metrics,
                workspaces: &self.indicator,
                workspace_metrics,
                launcher: &drawn.faces,
                buttons: &drawn.boxes,
                clock: &lines,
                clock_metrics: &metrics,
                clock_fonts: Some(&fonts),
                tasks: &self.tasks,
                boxes: self.boxes.as_deref(),
                tray: self.tray.shown(),
                anchor: self.anchor,
                more_metrics,
            };
            let id = bar.id;
            let (mut scene, mut targets) = layout::layout(config, &content, size, |item| {
                self.pointer.state((id, item))
            });
            // First among the targets, as it lies over the others.
            let sign = self.trouble.as_ref().map(|_| {
                let (sign, target) =
                    layout::sign(config.alert_color, size, config.panel.background);
                targets.insert(0, target);
                sign
            });
            // Tasks move under a resting pointer.
            if self.pointer_bar == Some(id) {
                let (x, y) = self.pointer_at;
                let over = layout::target_at(&targets, x, y).map(|item| (id, item));
                if over != self.pointer.over() {
                    self.pointer.moved(over);
                    scene = layout::layout(config, &content, size, |item| {
                        self.pointer.state((id, item))
                    })
                    .0;
                }
            }
            scene.extend(sign);
            bar.targets = targets;
            bar.draw(
                scene,
                size,
                scale,
                &mut self.text,
                &mut self.icons,
                shm,
                queue,
            );
        }
    }

    /// The clock only ticks while a bar shows it, and as often as it or its open tooltip changes.
    fn set_alarm(&mut self) {
        let tooltip = self
            .tooltips
            .shown()
            .is_some_and(|(bar, item)| self.item_of(bar, item) == Some(Item::Clock));
        let clock_step = self
            .outputs
            .iter()
            .filter_map(|o| o.bar.as_ref())
            .filter(|b| {
                let section = b.section.and_then(|i| self.sections.get(i));
                let panel = &section.unwrap_or(&self.config).panel;
                self.config.leaves(panel).any(|i| i == Item::Clock)
            })
            .map(|b| self.steps[usize::from(b.edge.horizontal())])
            .min();
        let step = clock_step.map(|mut step| {
            if tooltip {
                step = step.min(self.tooltip_step);
            }
            step
        });
        let step = step.map(|step| self.calendar_step().map_or(step, |c| step.min(c)));
        if step == self.armed {
            return;
        }
        let next = step.map(|step| clock::next_tick(Timestamp::now().as_second(), step));
        match self.alarm.set(next) {
            Ok(()) => self.armed = step,
            Err(e) => eprintln!("specbar: cannot set the clock timer: {e}"),
        }
    }

    fn bar_mut(&mut self, id: u32) -> Option<&mut Bar> {
        self.outputs
            .iter_mut()
            .filter_map(|o| o.bar.as_mut())
            .find(|b| b.id == id)
    }

    /// Forget the pointer if the bar under it has gone.
    fn check_pointer(&mut self) {
        if let Some(id) = self.pointer_bar
            && self.bar_mut(id).is_none()
        {
            self.pointer_bar = None;
            self.pointer.left();
            self.dirty = true;
        }
    }

    /// A window's properties are complete.
    pub(super) fn window_done(&mut self, id: u64) {
        // Icons are only the taskbar's.
        if self.windows.done(id) && self.config.shows(Item::Taskbar) {
            self.find_icon(id);
        }
        self.tasks_changed();
    }

    fn find_icon(&mut self, id: u64) {
        if let Some(window) = self.windows.get(id) {
            let icons = &mut self.icons;
            let icon = self.apps.icon(&window.app_id, |name| icons.has(name));
            self.windows.set_icon(id, icon);
        }
    }

    /// Redraw only if the taskbar would look different: a new title does not.
    pub(super) fn tasks_changed(&mut self) {
        let tasks = self.windows.tasks();
        let anchor = self.windows.last_active();
        // One box per workspace while the IPC places the windows, or is about to for the first
        // time. Otherwise one list, so that no window is lost.
        let placed = self.ipc.starting() || (self.ipc.up() && !self.placement.mismatch());
        let boxes = (placed && !self.workspaces.list().is_empty())
            .then(|| placement::boxes(&tasks, &self.workspaces));
        let indicator = if self.config.shows(Item::Workspaces) {
            let placed: &[Task] = if marks(&self.config) { &tasks } else { &[] };
            indicator::cells(&self.workspaces, placed, self.config.workspaces.label)
        } else {
            Vec::new()
        };
        if indicator != self.indicator {
            self.indicator = indicator;
            self.dirty = true;
        }
        if tasks != self.tasks || anchor != self.anchor || boxes != self.boxes {
            (self.tasks, self.anchor, self.boxes) = (tasks, anchor, boxes);
            self.dirty = true;
        }
    }

    /// The workspaces are complete.
    pub(super) fn workspaces_done(&mut self) {
        let epoch = self.workspaces.epoch();
        if !self.workspaces.done() {
            return;
        }
        let ids = self.workspace_ids();
        self.asked.told(self.workspaces.current(), &ids);
        // Names and order are what the tree is matched by. A mere switch needs no new one.
        if self.workspaces.epoch() != epoch {
            self.ipc.want_tree();
        }
        self.tasks_changed();
    }

    fn ipc_update(&mut self, update: Update) {
        self.layouts_changed();
        self.osd_layout();
        match update {
            Update::Nothing | Update::Layouts => return,
            Update::Tree(tree, stamp) => {
                let before = self.placement.mismatch();
                self.placement.apply(
                    &tree,
                    stamp,
                    &mut self.windows,
                    self.toplevels.objects(),
                    &self.workspaces,
                );
                if self.placement.mismatch() && !before {
                    eprintln!(
                        "specbar: labwc IPC: it knows none of the windows; {}",
                        if self.config.shows(Item::Taskbar) {
                            "showing one list of them"
                        } else {
                            "not marking workspaces"
                        }
                    );
                }
            }
            Update::Lost => self.placement.reset(&mut self.windows),
        }
        self.tasks_changed();
    }

    fn workspace_ids(&self) -> Vec<u64> {
        self.workspaces.list().iter().map(|w| w.id).collect()
    }

    /// What a button or the wheel does to the task of `window`. In the box of another workspace
    /// it first switches there, as tint2 does, except to close; and there is nothing to minimize
    /// by a click.
    fn act(&self, window: u64, mut action: Action, item: ItemId, seat: u32) {
        let elsewhere = item.group != 0 && self.workspaces.current() != Some(item.group);
        if elsewhere && !matches!(action, Action::Close | Action::None) {
            self.ext.activate(item.group);
            if action == Action::ToggleIconify {
                action = Action::Toggle;
            }
        }
        let Some(state) = self.windows.get(window).map(|w| w.state) else {
            return;
        };
        let active = self
            .tasks
            .iter()
            .any(|t| t.window == window && t.state == TaskState::Active);
        let Some(seat) = self.seats.iter().find(|s| s.name == seat) else {
            return;
        };
        let bar = self
            .outputs
            .iter()
            .filter_map(|o| o.bar.as_ref())
            .find(|b| Some(b.id) == self.pointer_bar);
        let at = bar.and_then(|bar| {
            let target = bar.targets.iter().find(|t| t.id == item)?;
            Some((bar.surface(), target.rect))
        });
        self.toplevels
            .act(window, (state, active), action, &seat.proxy, at);
    }

    /// The end of a pointer frame: act once for each notch of the wheel over a task.
    fn scrolled(&mut self, seat: u32, queue: &QueueHandle<Self>) {
        self.menu_scrolled();
        self.calendar_scrolled();
        self.panel_scrolled();
        let over = self.pointer.over();
        let notches = self.scroll.frame(over);
        let Some((bar, item)) = over else {
            return;
        };
        match self.item_of(bar, item) {
            Some(Item::Volume) => return self.volume_scroll(notches),
            Some(Item::Brightness) => return self.brightness_scroll(notches),
            Some(Item::KeyboardLayout) => return self.keyboard_layout_scroll(notches),
            Some(Item::Media) => return self.media_scroll(notches),
            Some(Item::Script(_)) => return self.script_scroll(bar, item, notches, queue),
            Some(Item::Workspaces) => {
                let ids = self.workspace_ids();
                // Up is the previous one.
                if let Some(id) = self.asked.step(&ids, notches) {
                    self.ext.activate(id);
                }
                return;
            }
            _ => {}
        }
        if let Some(name) = self.button_at(bar, item) {
            let name = name.to_owned();
            return self.button_scroll(&name, notches, queue);
        }
        if let Part::Tray(key) = item.part {
            return self.tray_scroll(key, notches);
        }
        let Part::Window(window) = item.part else {
            return;
        };
        let taskbar = &self.config.taskbar;
        let action = if notches < 0 {
            taskbar.mouse_scroll_up
        } else {
            taskbar.mouse_scroll_down
        };
        for _ in 0..notches.unsigned_abs() {
            self.act(window, action, item, seat);
        }
    }

    /// The wheel ends a tooltip, except those of the volume, the brightness, the keyboard layout
    /// and the media, which show what the wheel does.
    fn dismiss_by_wheel(&mut self) {
        let volume = self.pointer.over().is_some_and(|(bar, item)| {
            let item = self.item_of(bar, item);
            matches!(
                item,
                Some(Item::Volume | Item::Brightness | Item::KeyboardLayout | Item::Media)
            )
        });
        self.tooltips.dismissed |= !volume;
    }

    fn pointer_at(&mut self, id: u32, x: f64, y: f64) {
        self.pointer_at = (x, y);
        let target = self
            .bar_mut(id)
            .and_then(|bar| layout::target_at(&bar.targets, x, y));
        let over = target.map(|item| (id, item));
        // Within one item nothing looks different.
        self.dirty |= over != self.pointer.over();
        self.pointer.moved(over);
    }

    fn click(
        &mut self,
        (bar, item): (u32, ItemId),
        button: u32,
        (serial, seat): (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        // The sign is of no panel item.
        if item == SIGN && button == BTN_LEFT {
            return self.open_mistakes(bar, (serial, seat), queue);
        }
        match self.item_of(bar, item) {
            Some(Item::Taskbar) => {
                let taskbar = &self.config.taskbar;
                let (window, action) = match (item.part, button) {
                    (Part::Window(window), BTN_LEFT) => (window, taskbar.mouse_left),
                    (Part::Window(window), BTN_MIDDLE) => (window, taskbar.mouse_middle),
                    (Part::Window(window), BTN_RIGHT) => (window, taskbar.mouse_right),
                    // Focusing the first of the next page turns to it.
                    (Part::More(window), BTN_LEFT) => (window, Action::Toggle),
                    (Part::Box, BTN_LEFT) => return self.ext.activate(item.group),
                    _ => return,
                };
                self.act(window, action, item, seat);
            }
            Some(Item::Workspaces) => {
                if let (Part::Box, BTN_LEFT) = (item.part, button) {
                    self.asked.ask(item.group);
                    self.ext.activate(item.group);
                }
            }
            Some(Item::Tray) => {
                let Part::Tray(key) = item.part else {
                    return;
                };
                self.tray_click(key, button, (serial, seat), queue);
            }
            Some(Item::Battery) if button == BTN_LEFT => {
                if let Some(command) = &self.config.battery.command {
                    self.children.borrow_mut().shell(command);
                }
            }
            Some(Item::Volume) => self.volume_click(item, button, (serial, seat), queue),
            Some(Item::MicrophoneInUse) => self.microphone_click(button),
            Some(Item::Brightness) => self.brightness_click(button, (serial, seat), queue),
            Some(Item::KeepAwake) => self.keep_awake_click(button),
            Some(Item::KeyboardLayout) if button == BTN_LEFT => self.ipc.switch(Step::Next),
            Some(Item::Media) => self.media_click(button),
            Some(Item::Script(_)) => {
                self.script_click(bar, item, button, (serial, seat), queue);
            }
            Some(Item::Clock) => match self.clock_click(button) {
                Some(&ClockClick::Calendar(months)) => {
                    self.open_calendar(item, months, (serial, seat), queue);
                }
                Some(ClockClick::Run(command)) => self.children.borrow_mut().shell(command),
                Some(ClockClick::Nothing) | None => {}
            },
            Some(Item::Launcher | Item::Buttons(_)) => {
                if let Some(name) = self.button_at(bar, item) {
                    let name = name.to_owned();
                    return self.button_click((bar, item), &name, button, (serial, seat), queue);
                }
                let Part::Entry(index) = item.part else {
                    return;
                };
                let cell = self.entries.as_ref().and_then(|e| e.launcher.get(index));
                let Some(Cell::App(entry)) = cell else {
                    return;
                };
                if button != BTN_LEFT {
                    return;
                }
                let command = launcher::command(entry, &self.config.launcher.terminal);
                self.launch(command, Some((serial, seat)), queue);
            }
            _ => {}
        }
    }

    /// Starts `command` with an activation token for the click `input`, the serial and seat of
    /// a button on the bar under the pointer.
    fn launch(&mut self, command: Command, input: Option<(u32, u32)>, queue: &QueueHandle<Self>) {
        let surface = self
            .outputs
            .iter()
            .filter_map(|o| o.bar.as_ref())
            .find(|b| Some(b.id) == self.pointer_bar)
            .map(|b| b.surface());
        let click = input.zip(surface).and_then(|((serial, seat), surface)| {
            let seat = self.seats.iter().find(|s| s.name == seat)?;
            Some(Click {
                serial,
                seat: &seat.proxy,
                surface,
            })
        });
        self.activation.launch(command, click, queue);
    }

    /// The same for a command line, run by `sh -c`.
    fn launch_shell(&mut self, line: &str, input: Option<(u32, u32)>, queue: &QueueHandle<Self>) {
        let mut command = Command::new("sh");
        command.arg("-c").arg(line);
        launcher::set_token(&mut command, None);
        self.launch(command, input, queue);
    }

    /// The arrow, on entering a bar.
    fn set_cursor(
        &mut self,
        pointer: &wl_pointer::WlPointer,
        serial: u32,
        scale: u32,
        queue: &QueueHandle<Self>,
    ) {
        let device = self
            .seats
            .iter()
            .filter_map(|s| s.pointer.as_ref())
            .find(|(p, _)| p == pointer)
            .and_then(|(_, device)| device.as_ref());
        if let Some(device) = device {
            device.set_shape(serial, Shape::Default);
            return;
        }

        let (Some(connection), Some(shm), Some(compositor)) = (
            &self.connection,
            &self.globals.shm,
            &self.globals.compositor,
        ) else {
            return;
        };
        if self.cursor.as_ref().is_none_or(|c| c.scale != scale) {
            let size = std::env::var("XCURSOR_SIZE")
                .ok()
                .and_then(|s| s.parse().ok())
                .filter(|s| (1..=256).contains(s))
                .unwrap_or(24);
            let Ok(theme) = CursorTheme::load(connection, shm.clone(), size * scale) else {
                return;
            };
            if let Some(old) = self.cursor.take() {
                old.surface.destroy();
            }
            self.cursor = Some(Cursor {
                scale,
                theme,
                surface: compositor.create_surface(queue, 0),
            });
        }
        let Some(cursor) = &mut self.cursor else {
            return;
        };
        let name = if cursor.theme.get_cursor("default").is_some() {
            "default"
        } else {
            "left_ptr"
        };
        let Some(image) = cursor.theme.get_cursor(name) else {
            return;
        };
        let image = &image[0];
        let (width, height) = image.dimensions();
        let (x, y) = image.hotspot();
        let scale = cursor.scale as i32;
        if cursor.surface.version() >= 3 {
            cursor.surface.set_buffer_scale(scale);
        }
        cursor.surface.attach(Some(image), 0, 0);
        cursor.surface.damage(0, 0, width as i32, height as i32);
        cursor.surface.commit();
        pointer.set_cursor(
            serial,
            Some(&cursor.surface),
            x as i32 / scale,
            y as i32 / scale,
        );
    }
}

impl event_loop::App for App {
    fn start(&mut self, connection: &Connection, queue: &QueueHandle<Self>) {
        self.connection = Some(connection.clone());
        let display = connection.display();
        display.get_registry(queue, ());
        display.sync(queue, Sync::Start);
    }

    fn update(&mut self, queue: &QueueHandle<Self>) -> Result<(), Error> {
        if let Some(error) = self.fatal.take() {
            return Err(error);
        }
        if let Some(config) = self.source.changed() {
            self.apply(config, queue);
        }
        // Also without anything else to apply: a file that is right again may say what is in use.
        if self.trouble.as_ref() != self.source.trouble() {
            self.trouble = self.source.trouble().cloned();
            self.dirty = true;
        }
        // Once the pointer has left, the wheel counts from the current workspace again.
        let on_indicator = self
            .pointer
            .over()
            .is_some_and(|(bar, item)| self.item_of(bar, item) == Some(Item::Workspaces));
        if !on_indicator {
            self.asked.forget();
        }
        self.update_tray();
        self.update_battery();
        self.update_media();
        self.update_volume();
        self.update_brightness();
        let changed = std::mem::take(&mut self.dirty);
        if changed && self.ready {
            self.arrange_bars(queue);
            // After the bars: what no bar shows does not run.
            self.sync_scripts();
            self.sync_keep_awake(queue);
            self.check_pointer();
            self.draw_bars(queue);
        }
        self.update_repeat(queue);
        self.update_menu(queue);
        self.update_calendar(changed, queue);
        self.update_volume_panel(queue);
        self.update_script_panel(queue);
        self.update_mistakes(queue);
        self.update_osd(queue);
        // Once all popups are opened and closed for this turn.
        self.update_keyboard(queue);
        if self.ready {
            self.update_tooltip(queue);
        }
        self.set_alarm();
        self.repeat.arm(&self.runtime);
        self.app_menu.arm(&self.runtime);
        Ok(())
    }

    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let mut woken = self.activation.poll(cx);
        if self.source.poll(cx).is_ready() {
            woken = Poll::Ready(());
        }
        let stamp = Stamp {
            windows: self.windows.last_id(),
            workspaces: self.workspaces.epoch(),
        };
        if let Poll::Ready(update) = self.ipc.poll(cx, stamp) {
            self.ipc_update(update);
            woken = Poll::Ready(());
        }
        if self.tray.poll(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.battery.battery.poll(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.media.poll(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.script_words.poll(cx).is_ready() {
            self.load_script_words();
            self.dirty = true;
            woken = Poll::Ready(());
        }
        if self.poll_scripts(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.poll_brightness(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.volume.poll(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.poll_osd(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.tooltips.poll(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.menus.poll(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.app_menu.poll(cx).is_ready() || self.repeat.poll(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.calendar.poll(cx).is_ready() {
            woken = Poll::Ready(());
        }
        if self.armed.is_some()
            && let Poll::Ready(result) = self.alarm.poll(cx)
        {
            if let Err(e) = result {
                eprintln!("specbar: the clock timer failed: {e}");
            }
            self.armed = None;
            self.dirty = true;
            woken = Poll::Ready(());
        }
        if let Some(watch) = &self.zone_watch
            && let Poll::Ready(result) = watch.poll(cx)
        {
            match result {
                Ok(()) => self.time_zone = self.zone.load(),
                Err(e) => {
                    eprintln!("specbar: cannot watch the time zone: {e}");
                    self.zone_watch = None;
                }
            }
            self.dirty = true;
            woken = Poll::Ready(());
        }
        woken
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(
        app: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => {
                macro_rules! bind {
                    ($max:expr, $data:expr) => {
                        registry.bind(name, version.min($max), queue, $data)
                    };
                }
                let globals = &mut app.globals;
                match interface.as_str() {
                    "wl_compositor" => globals.compositor = Some(bind!(6, ())),
                    "wl_shm" => globals.shm = Some(bind!(1, ())),
                    "zwlr_layer_shell_v1" => globals.layer_shell = Some(bind!(4, ())),
                    "wp_viewporter" => globals.viewporter = Some(bind!(1, ())),
                    "zwp_idle_inhibit_manager_v1" => {
                        globals.idle_inhibit = Some(bind!(1, ()));
                        app.dirty = true;
                    }
                    "wp_fractional_scale_manager_v1" => globals.fractional = Some(bind!(1, ())),
                    "wp_cursor_shape_manager_v1" => globals.cursor_shape = Some(bind!(1, ())),
                    "zwlr_foreign_toplevel_manager_v1" => {
                        globals.registry = Some(registry.clone());
                        globals.toplevels = Some((name, version));
                        app.bind_toplevels(queue);
                    }
                    "ext_workspace_manager_v1" => {
                        globals.registry = Some(registry.clone());
                        globals.workspaces = Some((name, version));
                        app.bind_workspaces(queue);
                    }
                    "wl_data_device_manager" => app.calendar.manager = Some(bind!(3, ())),
                    "xdg_wm_base" => globals.wm_base = Some(bind!(6, ())),
                    "xdg_activation_v1" => {
                        let manager: XdgActivationV1 = bind!(1, ());
                        app.activation.manager = Some(manager);
                    }
                    "wl_output" => {
                        app.outputs.push(Output {
                            name,
                            connector: String::new(),
                            description: String::new(),
                            described: version < 2,
                            proxy: bind!(4, name),
                            scale: 1,
                            mode: None,
                            turned: false,
                            bar: None,
                            closes: 0,
                            closed: false,
                        });
                        app.dirty = true;
                    }
                    "wl_seat" => app.seats.push(Seat {
                        name,
                        proxy: bind!(8, name),
                        pointer: None,
                        keyboard: None,
                        data_device: None,
                    }),
                    _ => {}
                }
            }
            wl_registry::Event::GlobalRemove { name } => {
                // Popups before the surface they hang on.
                if app
                    .outputs
                    .iter()
                    .any(|o| o.name == name && o.bar.as_ref().is_some_and(|b| app.menus.on(b.id)))
                {
                    app.close_menu();
                }
                if app.outputs.iter().any(|o| {
                    o.name == name && o.bar.as_ref().is_some_and(|b| app.calendar.on(b.id))
                }) {
                    app.close_calendar();
                }
                if app
                    .outputs
                    .iter()
                    .any(|o| o.name == name && o.bar.as_ref().is_some_and(|b| app.panel.on(b.id)))
                {
                    app.close_volume_panel();
                }
                if app.outputs.iter().any(|o| {
                    o.name == name && o.bar.as_ref().is_some_and(|b| app.script_panel.on(b.id))
                }) {
                    app.close_script_panel();
                }
                if app.outputs.iter().any(|o| {
                    o.name == name && o.bar.as_ref().is_some_and(|b| app.mistakes.on(b.id))
                }) {
                    app.close_mistakes();
                }
                app.osd_output_gone(name);
                app.outputs.retain(|o| o.name != name);
                app.seats.retain_mut(|seat| {
                    if seat.name != name {
                        return true;
                    }
                    seat.drop_pointer();
                    seat.drop_keyboard();
                    seat.drop_data_device();
                    if seat.proxy.version() >= 5 {
                        seat.proxy.release();
                    }
                    false
                });
                app.dirty = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, Sync> for App {
    fn event(
        app: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        sync: &Sync,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let wl_callback::Event::Done { .. } = event else {
            return;
        };
        match sync {
            Sync::Start => {
                app.ready = true;
                let globals = &app.globals;
                app.fatal = [
                    (globals.compositor.is_none(), "wl_compositor"),
                    (globals.shm.is_none(), "wl_shm"),
                    (globals.layer_shell.is_none(), "zwlr_layer_shell_v1"),
                ]
                .into_iter()
                .find(|(missing, _)| *missing)
                .map(|(_, name)| Error::Missing(name));
            }
            Sync::Grab => app.grab_popups().for_each(Popup::start),
            Sync::Recreate(name) => {
                if let Some(output) = app.outputs.iter_mut().find(|o| o.name == *name) {
                    output.closed = false;
                }
            }
        }
        app.dirty = true;
    }
}

impl Dispatch<wl_output::WlOutput, u32> for App {
    fn event(
        app: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(output) = app.outputs.iter_mut().find(|o| o.name == *name) else {
            return;
        };
        match event {
            wl_output::Event::Mode {
                flags,
                width,
                height,
                ..
            } => {
                let current =
                    matches!(flags, WEnum::Value(f) if f.contains(wl_output::Mode::Current));
                if current && width > 0 && height > 0 {
                    let max = MAX_LENGTH as i32;
                    output.mode = Some((width.min(max), height.min(max)));
                }
            }
            wl_output::Event::Geometry { transform, .. } => {
                use wl_output::Transform;
                output.turned = matches!(
                    transform,
                    WEnum::Value(
                        Transform::_90
                            | Transform::_270
                            | Transform::Flipped90
                            | Transform::Flipped270
                    )
                );
            }
            wl_output::Event::Scale { factor } => {
                output.scale = u32::try_from(factor).unwrap_or(1).clamp(1, 8);
            }
            wl_output::Event::Name { name } => output.connector = name,
            wl_output::Event::Description { description } => output.description = description,
            wl_output::Event::Done => {
                output.described = true;
                app.dirty = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, u32> for App {
    fn event(
        app: &mut Self,
        _: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        id: &u32,
        connection: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                if app.osd_configure(*id, serial, (width, height)) {
                    return;
                }
                if let Some(bar) = app.bar_mut(*id) {
                    // Zero leaves the choice to the bar: its thickness.
                    let or_thickness = |side| match side {
                        0 => bar.thickness,
                        side => side,
                    };
                    let size = (
                        or_thickness(width).min(MAX_LENGTH) as i32,
                        or_thickness(height).min(MAX_LENGTH) as i32,
                    );
                    bar.configure(serial, size);
                    app.dirty = true;
                }
            }
            zwlr_layer_surface_v1::Event::Closed => {
                if app.osd_closed(*id) {
                    return;
                }
                if app.menus.on(*id) {
                    app.close_menu();
                }
                if app.calendar.on(*id) {
                    app.close_calendar();
                }
                if app.panel.on(*id) {
                    app.close_volume_panel();
                }
                if app.script_panel.on(*id) {
                    app.close_script_panel();
                }
                if app.mistakes.on(*id) {
                    app.close_mistakes();
                }
                let Some(output) = app
                    .outputs
                    .iter_mut()
                    .find(|o| o.bar.as_ref().is_some_and(|b| b.id == *id))
                else {
                    return;
                };
                output.bar = None;
                output.closed = true;
                output.closes += 1;
                // Usually the output is going away, and its removal arrives before the answer.
                if output.closes <= MAX_CLOSES {
                    connection
                        .display()
                        .sync(queue, Sync::Recreate(output.name));
                }
                app.dirty = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_surface::WlSurface, u32> for App {
    fn event(
        app: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if app.osd_surface_event(*id, &event) {
            return;
        }
        if let wl_surface::Event::PreferredBufferScale { factor } = event
            && let Some(bar) = app.bar_mut(*id)
        {
            bar.preferred_scale = u32::try_from(factor).ok().filter(|f| (1..=8).contains(f));
            app.dirty = true;
        }
    }
}

impl Dispatch<WpFractionalScaleV1, u32> for App {
    fn event(
        app: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && !app.osd_fraction(*id, scale)
            && let Some(bar) = app.bar_mut(*id)
        {
            bar.preferred_fraction = Some(scale).filter(|s| *s > 0);
            app.dirty = true;
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, Arc<AtomicBool>> for App {
    fn event(
        app: &mut Self,
        _: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        free: &Arc<AtomicBool>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            free.store(true, Ordering::Relaxed);
            // In case a draw waited for a buffer.
            app.dirty = true;
        }
    }
}

impl Dispatch<wl_seat::WlSeat, u32> for App {
    fn event(
        app: &mut Self,
        proxy: &wl_seat::WlSeat,
        event: wl_seat::Event,
        name: &u32,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        else {
            return;
        };
        let Some(seat) = app.seats.iter_mut().find(|s| s.name == *name) else {
            return;
        };
        if !capabilities.contains(wl_seat::Capability::Keyboard) {
            seat.drop_keyboard();
        } else if seat.keyboard.is_none() {
            seat.keyboard = Some(proxy.get_keyboard(queue, *name));
        }
        if !capabilities.contains(wl_seat::Capability::Pointer) {
            seat.drop_pointer();
            app.pointer_bar = None;
            app.pointer.left();
            app.dirty = true;
        } else if seat.pointer.is_none() {
            let pointer = proxy.get_pointer(queue, *name);
            let device = app
                .globals
                .cursor_shape
                .as_ref()
                .map(|manager| manager.get_pointer(&pointer, queue, ()));
            seat.pointer = Some((pointer, device));
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, u32> for App {
    fn event(
        app: &mut Self,
        pointer: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        seat: &u32,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                if app.menu_enter(&surface, surface_x, surface_y) {
                    let scale = app.menus.scale().div_ceil(crate::paint::UNSCALED);
                    app.set_cursor(pointer, serial, scale, queue);
                    return;
                }
                if app.calendar_enter(&surface, surface_x, surface_y) {
                    let scale = app.calendar.scale().div_ceil(crate::paint::UNSCALED);
                    app.set_cursor(pointer, serial, scale, queue);
                    return;
                }
                if app.script_panel_enter(&surface) {
                    let scale = app.script_panel.scale().div_ceil(crate::paint::UNSCALED);
                    app.set_cursor(pointer, serial, scale, queue);
                    return;
                }
                if app.mistakes_enter(&surface) {
                    let scale = app.mistakes.scale().div_ceil(crate::paint::UNSCALED);
                    app.set_cursor(pointer, serial, scale, queue);
                    return;
                }
                if app.panel_enter(&surface, surface_x, surface_y) {
                    let scale = app.panel.scale().div_ceil(crate::paint::UNSCALED);
                    app.set_cursor(pointer, serial, scale, queue);
                    return;
                }
                let Some((id, scale)) = app.outputs.iter().find_map(|o| {
                    let bar = o.bar.as_ref().filter(|b| *b.surface() == surface)?;
                    Some((bar.id, bar.scale(o.scale).div_ceil(crate::paint::UNSCALED)))
                }) else {
                    return;
                };
                // A held slider of the panel goes on over its bar.
                if app.panel_enter_bar(id, surface_x, surface_y) {
                    app.set_cursor(pointer, serial, scale, queue);
                    return;
                }
                app.pointer_bar = Some(id);
                app.tooltips.dismissed = false;
                app.set_cursor(pointer, serial, scale, queue);
                app.scroll.stop();
                app.pointer_at(id, surface_x, surface_y);
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if app.menus.under.is_some() {
                    app.menu_motion(surface_x, surface_y);
                } else if app.calendar.under {
                    app.calendar_motion(surface_x, surface_y);
                } else if app.panel.under {
                    app.panel_motion(surface_x, surface_y);
                } else if app.panel.away() {
                    app.panel_motion_on_bar(surface_x, surface_y);
                } else if let Some(id) = app.pointer_bar {
                    app.tooltips.dismissed &= app.pointer.holding();
                    app.pointer_at(id, surface_x, surface_y);
                }
            }
            wl_pointer::Event::Leave { .. } => {
                app.menu_leave();
                app.calendar_leave();
                app.panel_leave();
                app.script_panel.under = false;
                app.mistakes.under = false;
                app.scroll.stop();
                app.pointer_bar = None;
                app.pointer.left();
                app.dirty = true;
            }
            wl_pointer::Event::Button {
                serial,
                button,
                state: WEnum::Value(state),
                ..
            } => {
                if state == wl_pointer::ButtonState::Pressed {
                    app.tooltips.dismissed = true;
                    // A press on the bar ends a menu, and does nothing else.
                    if app.menus.under.is_none() && app.menus.busy() {
                        app.close_menu();
                    } else if !app.calendar.under && app.calendar.is_open() {
                        // As with a menu: it closes, and nothing else. But the clock's button
                        // of another view goes on to its click, which replaces this one.
                        if app.calendar_switches(button) {
                            app.pointer.pressed(button);
                        } else {
                            app.close_calendar();
                        }
                    } else if app.script_panel.under || app.mistakes.under {
                        // Nothing in them is to be clicked.
                    } else if app.script_panel.is_open() {
                        app.close_script_panel();
                    } else if app.mistakes.is_open() {
                        // Also on the sign, which so closes what it has opened.
                        app.close_mistakes();
                    } else if app.panel.under {
                        app.panel_button(button, true, (serial, *seat), queue);
                    } else if app.panel.is_open() {
                        app.close_volume_panel();
                    } else {
                        app.pointer.pressed(button);
                    }
                } else if app.menus.under.is_some() {
                    app.menu_click((serial, *seat), queue);
                } else if app.panel.under || app.panel.away() {
                    app.panel_button(button, false, (serial, *seat), queue);
                } else if app.calendar.under {
                    if button == BTN_LEFT {
                        app.calendar_click((serial, *seat), queue);
                    }
                } else if let Some((on, button)) = app.pointer.released(button) {
                    app.click(on, button, (serial, *seat), queue);
                }
                app.dirty = true;
            }
            wl_pointer::Event::Axis {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                time,
            } => {
                app.media.wheel(time);
                app.dismiss_by_wheel();
                app.scroll.distance(value);
                app.menus.scroll.distance(value);
                app.calendar.scroll.distance(value);
                app.panel.scroll.distance(value);
                // Without frames, each event stands alone.
                if pointer.version() < 5 {
                    app.scrolled(*seat, queue);
                }
            }
            wl_pointer::Event::AxisValue120 {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value120,
            } => {
                app.dismiss_by_wheel();
                app.scroll.value120(value120);
                app.menus.scroll.value120(value120);
                app.calendar.scroll.value120(value120);
                app.panel.scroll.value120(value120);
            }
            wl_pointer::Event::AxisDiscrete {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                discrete,
            } => {
                app.dismiss_by_wheel();
                app.scroll.discrete(discrete);
                app.menus.scroll.discrete(discrete);
                app.calendar.scroll.discrete(discrete);
                app.panel.scroll.discrete(discrete);
            }
            wl_pointer::Event::AxisStop {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                ..
            } => {
                app.scroll.stop();
                app.menus.scroll.stop();
                app.calendar.scroll.stop();
                app.panel.scroll.stop();
            }
            wl_pointer::Event::Frame => app.scrolled(*seat, queue),
            _ => {}
        }
    }
}

impl Dispatch<XdgWmBase, ()> for App {
    fn event(
        _: &mut Self,
        wm_base: &XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl App {
    /// The popup of this id, if it still exists.
    fn popup_mut(&mut self, id: u32) -> Option<&mut Popup> {
        self.outputs
            .iter_mut()
            .filter_map(|o| o.bar.as_mut()?.popup.as_mut())
            .chain(self.menus.popups())
            .chain(self.calendar.popup())
            .chain(self.panel.popup())
            .chain(self.script_panel.popup())
            .chain(self.mistakes.popup())
            .find(|p| p.id == id)
    }
}

impl Dispatch<XdgSurface, u32> for App {
    fn event(
        app: &mut Self,
        _: &XdgSurface,
        event: xdg_surface::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event
            && let Some(popup) = app.popup_mut(*id)
        {
            popup.configure(serial);
        }
    }
}

impl Dispatch<XdgPopup, u32> for App {
    fn event(
        app: &mut Self,
        _: &XdgPopup,
        event: xdg_popup::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_popup::Event::Configure { x, y, .. } => {
                if let Some(popup) = app.popup_mut(*id) {
                    popup.at = (x, y);
                }
            }
            xdg_popup::Event::Repositioned { token } => {
                if let Some(popup) = app.popup_mut(*id) {
                    popup.repositioned(token);
                }
            }
            xdg_popup::Event::PopupDone if app.menus.has(*id) => app.close_menu(),
            xdg_popup::Event::PopupDone if app.calendar.has(*id) => app.close_calendar(),
            xdg_popup::Event::PopupDone if app.panel.has(*id) => app.close_volume_panel(),
            xdg_popup::Event::PopupDone if app.script_panel.has(*id) => app.close_script_panel(),
            xdg_popup::Event::PopupDone if app.mistakes.has(*id) => app.close_mistakes(),
            xdg_popup::Event::PopupDone if app.popup_mut(*id).is_some() => {
                // Closed by the compositor: not to be opened again before the pointer moves.
                app.tooltips.dismissed = true;
            }
            _ => {}
        }
    }
}

delegate_noop!(App: wl_compositor::WlCompositor);
delegate_noop!(App: wl_region::WlRegion);
delegate_noop!(App: XdgPositioner);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: wl_shm_pool::WlShmPool);
delegate_noop!(App: ZwlrLayerShellV1);
delegate_noop!(App: WpViewporter);
delegate_noop!(App: ZwpIdleInhibitManagerV1);
delegate_noop!(App: ZwpIdleInhibitorV1);
delegate_noop!(App: WpViewport);
delegate_noop!(App: WpFractionalScaleManagerV1);
delegate_noop!(App: WpCursorShapeManagerV1);
delegate_noop!(App: WpCursorShapeDeviceV1);
