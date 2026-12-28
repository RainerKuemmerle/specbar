//! Places the panel items along the bar, from its top or left end, and asks each to draw itself.
//! Every item registers what can be clicked, so that modules share hover and click handling.
//!
//! The geometry is that of a vertical bar: `y` runs along the bar and `x` across it. [`Axis`]
//! turns each rectangle into the bar's own coordinates as it is handed out, which changes nothing
//! for a vertical bar. Only text has a direction of its own.

use std::rc::Rc;

use crate::asb::Asb;
use crate::config::{Config, Edge, Font, Group, Item, Label, Orientation};
use crate::indicator::{Cell, Grid as CellGrid, MIN_CELL, Room};
use crate::placement::TaskBox;
use crate::scene::{Align, Op, Picture, Rect, Scene};
use crate::style::{Background, Color, Paint, State};
use crate::symbols::{self, Symbol};
use crate::text::LineMetrics;
use crate::windows::{Task, TaskState};

/// Something clickable: a part of the panel item at index `module`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemId {
    pub module: usize,
    /// Which of the item's boxes, so that a window can be in several: the workspace of a box of
    /// the taskbar, else 0.
    pub group: u64,
    pub part: Part,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// By position: a launcher icon, or 0 for the clock.
    Entry(usize),
    /// By the window's own number, so that a click cannot reach one that slid into its place.
    Window(u64),
    /// The cell standing for the tasks not shown; the window is the first of the next page.
    More(u64),
    /// The free space of a workspace's box.
    Box,
    /// A tray icon, by the item's own number.
    Tray(u64),
    /// The sign for a configuration with a mistake, which is of no panel item.
    Sign,
}

/// Of no panel item, so that a click on it does nothing.
pub const SIGN: ItemId = ItemId {
    module: usize::MAX,
    group: 0,
    part: Part::Sign,
};

/// The side of the sign, in logical pixels, where the bar is thick enough.
const SIGN_SIDE: i32 = 14;

/// The sign over the start of a bar of `size`, its top or left end: over what is there, so that
/// nothing moves for it and a full or thin bar shows it too. Where the bar's `background` has
/// round corners, the sign moves in far enough to be whole.
pub fn sign(
    color: Color,
    (width, height): (i32, i32),
    background: Option<Background>,
) -> (Op, Target) {
    let inset = background.map_or(0, |mut b| {
        // No rounder than the bar is thick.
        b.radius = b.radius.min(width.min(height).max(0).unsigned_abs() / 2);
        b.corner_room(i32::MAX)
    });
    let side = SIGN_SIDE.min(width - inset).min(height - inset).max(0);
    let rect = Rect {
        x: inset,
        y: inset,
        width: side,
        height: side,
    };
    // Black or white, whichever is read on the colour.
    let light = 299 * u32::from(color.r) + 587 * u32::from(color.g) + 114 * u32::from(color.b);
    let mark = if light > 110_000 {
        Color::rgb(0, 100)
    } else {
        Color::rgb(0xffffff, 100)
    };
    let symbol = Symbol::Alert { mark };
    let op = Op::Symbol {
        rect,
        symbol,
        color,
    };
    (op, Target { id: SIGN, rect })
}

/// A clickable area, in logical pixels of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub id: ItemId,
    pub rect: Rect,
}

pub fn target_at(targets: &[Target], x: f64, y: f64) -> Option<ItemId> {
    targets.iter().find(|t| t.rect.contains(x, y)).map(|t| t.id)
}

/// One icon of the tray.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayIcon {
    pub key: u64,
    pub picture: Picture,
    /// Drawn over the lower right quarter.
    pub overlay: Option<Picture>,
}

/// What a cell of the launcher or of a button box shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    /// An icon by theme name or path; empty for none.
    Icon(Rc<str>),
    Glyph {
        text: String,
        font: Font,
        color: Color,
        metrics: LineMetrics,
    },
}

/// What a module's icon is: the configured glyph, or the bar's own symbol where no font has it.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Glyph(String),
    Symbol(Symbol),
}

/// What a module with a glyph and a number under it shows: the volume, the brightness, and
/// without the number keep-awake.
#[derive(Clone, Debug, PartialEq)]
pub struct VolumeFace {
    pub mark: Mark,
    pub color: Color,
    /// The number under the glyph, if it is shown.
    pub percentage: Option<String>,
}

/// A picture and lines of text, as a script or the media item shows them, and how they measure.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptFace {
    pub mark: Option<ScriptMark>,
    /// Wrapped for the bar: the lines of a vertical one, or the one of a horizontal one.
    pub lines: Vec<String>,
    /// Of the text, the glyph and a symbolic icon.
    pub color: Color,
    /// Of the glyph's font and of the text's.
    pub metrics: [LineMetrics; 2],
    /// Of the glyph and of the widest line, in a horizontal bar.
    pub advances: [i32; 2],
}

/// The picture of a script.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptMark {
    Icon(Rc<str>),
    Glyph(String),
    /// Drawn by the bar, for a glyph that no font has.
    Symbol(Symbol),
}

/// Between a script's picture and its text in a horizontal bar.
const SCRIPT_GAP: i32 = 4;

/// How wide the texts of a horizontal bar are, in logical pixels. A vertical bar gives every
/// item its whole width and needs none of it.
#[derive(Clone, Debug, Default)]
pub struct Advances {
    /// The widest of the clock's lines.
    pub clock: i32,
    /// The battery's glyph.
    pub battery: i32,
    /// The volume's glyph, and the widest that its number gets.
    pub volume: [i32; 2],
    /// The same for the microphone in use, the brightness and keep-awake; only the brightness
    /// has a number.
    pub microphone: [i32; 2],
    pub brightness: [i32; 2],
    pub keep_awake: [i32; 2],
    /// The keyboard layout's short name.
    pub keyboard_layout: i32,
    /// One digit in the font of the count of tasks not shown.
    pub digit: i32,
    /// The labels of the workspace indicator, in its order, on every edge.
    pub labels: Vec<i32>,
}

/// Room at the ends of a text item in a horizontal bar, besides its padding, which alone is too
/// little beside text that does not have the whole width of a bar.
const TEXT_MARGIN: i32 = 4;

/// Which way a bar runs.
#[derive(Clone, Copy)]
struct Axis {
    horizontal: bool,
}

impl Axis {
    /// From the bar's coordinates to those along and across it, and back.
    fn turn(self, r: Rect) -> Rect {
        if self.horizontal {
            Rect {
                x: r.y,
                y: r.x,
                width: r.height,
                height: r.width,
            }
        } else {
            r
        }
    }

    /// `[x, y]` as across and along the bar.
    fn across_along(self, [x, y]: [u32; 2]) -> [u32; 2] {
        if self.horizontal { [y, x] } else { [x, y] }
    }
}

/// What the modules show and how their text measures.
pub struct Content<'a> {
    /// Of the bar that is laid out.
    pub edge: Edge,
    pub advances: Advances,
    /// The launcher's cells, in order.
    pub launcher: &'a [Face],
    /// The cells of each box of buttons.
    pub buttons: &'a [Vec<Face>],
    /// The clock's lines, formatted.
    pub clock: &'a [String],
    pub clock_metrics: &'a [LineMetrics],
    /// The lines' fonts where they were made to fit the bar; `None` for the configured ones.
    pub clock_fonts: Option<&'a [Font]>,
    /// The taskbar's entries, in order.
    pub tasks: &'a [Task],
    /// One box per workspace in place of the one list of `tasks`.
    pub boxes: Option<&'a [TaskBox]>,
    /// The tray's icons; `None` while there is no tray at all.
    pub tray: Option<&'a [TrayIcon]>,
    /// The battery's icon and its colour; `None` without a battery.
    pub battery: Option<(Mark, Color)>,
    /// Of the battery's font.
    pub battery_metrics: LineMetrics,
    /// `None` without a sound server or an output.
    pub volume: Option<&'a VolumeFace>,
    /// Of the volume's two fonts.
    pub volume_metrics: [LineMetrics; 2],
    /// `None` while nothing records.
    pub microphone: Option<&'a VolumeFace>,
    pub microphone_metrics: [LineMetrics; 2],
    pub brightness: Option<&'a VolumeFace>,
    pub brightness_metrics: [LineMetrics; 2],
    /// The button, and whether it is on.
    pub keep_awake: Option<(&'a VolumeFace, bool)>,
    pub keep_awake_metrics: [LineMetrics; 2],
    /// The short name of the active keyboard layout; `None` for no item.
    pub keyboard_layout: Option<&'a str>,
    /// Of the keyboard layout's font.
    pub keyboard_layout_metrics: LineMetrics,
    /// The cells of the workspace indicator; empty without the item or workspaces.
    pub workspaces: &'a [Cell],
    /// Of the indicator's font.
    pub workspace_metrics: LineMetrics,
    /// What each of [`Config::script_items`] shows; `None` for nothing.
    pub scripts: &'a [Option<ScriptFace>],
    /// What the media item shows; `None` without a player.
    pub media: Option<&'a ScriptFace>,
    /// The window that was active last, which chooses the page of too many tasks.
    pub anchor: Option<u64>,
    /// Of the clock's first font, for the count of tasks not shown.
    pub more_metrics: LineMetrics,
}

/// The scene and targets of a bar of the given size. `state` tells how the pointer treats an item.
pub fn layout(
    config: &Config,
    content: &Content<'_>,
    (width, height): (i32, i32),
    state: impl Fn(ItemId) -> State,
) -> (Scene, Vec<Target>) {
    let mut scene = Scene::new();
    let mut targets = Vec::new();
    let bounds = Rect {
        x: 0,
        y: 0,
        width,
        height,
    };
    let panel = &config.panel;
    let axis = Axis {
        horizontal: content.edge.horizontal(),
    };
    push_box(&mut scene, panel.background, bounds, State::Normal);
    let border = border_of(panel.background);
    let [x, y] = panel.padding.map(|p| p as i32);
    // From here on along and across the bar.
    let area = axis.turn(bounds.inset(border + x, border + y));
    let bounds = axis.turn(bounds);

    let mut slots = Vec::new();
    let mut entries = Vec::new();
    for item in &panel.items {
        let (group, members) = match item {
            Item::Group(n) => match config.groups.get(*n) {
                Some(group) => (Some(group), group.items.as_slice()),
                None => (None, [].as_slice()),
            },
            _ => (None, std::slice::from_ref(item)),
        };
        let (frame, width) = group.map_or((Frame::Own, area.width), |group| {
            let [x, y] = axis.across_along(group.padding).map(|p| p as i32);
            let border = border_of(group.background);
            let frame = Frame::member(group, border + x.min(y));
            (frame, (area.width - 2 * (border + x)).max(0))
        });
        let first = slots.len();
        for &item in members {
            // At most half of the bar, however many workspaces there are.
            let indicator = (item == Item::Workspaces)
                .then(|| Indicator::new(config, axis, content, frame, width, area.height / 2));
            let length = match &indicator {
                Some(indicator) => indicator.length,
                None => item_length(config, axis, content, item, frame, width),
            };
            slots.push(Slot {
                item,
                frame,
                width,
                length: length.min(MAX_LENGTH),
                indicator,
            });
        }
        entries.push(Entry {
            group,
            slots: first..slots.len(),
            filler: group.is_none() && *item == Item::Taskbar,
        });
    }
    let length_of = |entry: &Entry<'_>, slots: &[Slot]| {
        if entry.filler {
            return None;
        }
        let slots = &slots[entry.slots.clone()];
        Some(match entry.group {
            Some(group) => group_length(axis, group, slots),
            None => slots.first().map_or(0, |slot| slot.length),
        })
    };
    let lengths = |slots: &[Slot]| -> Vec<Option<i32>> {
        entries.iter().map(|e| length_of(e, slots)).collect()
    };
    let mut measured = lengths(&slots);
    // An item that shows nothing takes no spacing either.
    let shown = measured.iter().filter(|l| **l != Some(0)).count() as i32;
    let gaps = (panel.spacing as i32).saturating_mul((shown - 1).max(0));
    let fixed = measured
        .iter()
        .flatten()
        .fold(0i32, |sum, l| sum.saturating_add(*l));
    // The indicator gives way where the others leave too little.
    let excess = fixed.saturating_add(gaps).saturating_sub(area.height);
    if excess > 0 {
        for slot in &mut slots {
            if slot.indicator.is_some() && slot.length > 0 {
                let room = (slot.length - excess).max(1);
                let smaller = Indicator::new(config, axis, content, slot.frame, slot.width, room);
                slot.length = smaller.length.min(MAX_LENGTH);
                slot.indicator = Some(smaller);
            }
        }
        measured = lengths(&slots);
    }
    let fillers = measured.iter().filter(|l| l.is_none()).count() as i32;
    let fixed = measured
        .iter()
        .flatten()
        .fold(0i32, |sum, l| sum.saturating_add(*l));
    let mut free = area
        .height
        .saturating_sub(fixed)
        .saturating_sub(gaps)
        .max(0);
    let mut fillers_left = fillers;

    let mut top = area.y;
    let frames = Frames {
        config,
        content,
        axis,
        area,
        bounds,
    };
    for (entry, length) in entries.iter().zip(measured) {
        let length = length.unwrap_or_else(|| {
            let share = free / fillers_left;
            free -= share;
            fillers_left -= 1;
            share
        });
        let rect = Rect {
            y: top,
            height: length,
            ..area
        };
        match entry.group {
            None => {
                for module in entry.slots.clone() {
                    let out = (&mut scene, &mut targets);
                    frames.draw(out, &slots[module], module, rect, &state);
                }
            }
            Some(group) if length > 0 => {
                push_box(&mut scene, group.background, axis.turn(rect), State::Normal);
                let [x, y] = axis.across_along(group.padding).map(|p| p as i32);
                let border = border_of(group.background);
                let inner = rect.inset(border + x, border + y);
                let mut at = inner.y;
                for module in entry.slots.clone() {
                    let slot = &slots[module];
                    if slot.length == 0 {
                        continue;
                    }
                    let rect = Rect {
                        y: at,
                        height: slot.length,
                        ..inner
                    };
                    let out = (&mut scene, &mut targets);
                    frames.draw(out, slot, module, rect, &state);
                    continue_below(&mut at, slot.length, group.spacing);
                }
            }
            Some(_) => {}
        }
        continue_below(&mut top, length, panel.spacing);
    }
    (scene, targets)
}

/// The length of a group with the members `slots`: nothing while all of them are empty.
fn group_length(axis: Axis, group: &Group, slots: &[Slot]) -> i32 {
    let shown = slots.iter().filter(|s| s.length > 0).count();
    if shown == 0 {
        return 0;
    }
    let [_, y] = axis.across_along(group.padding).map(|p| p as i32);
    let gaps = i32::try_from(shown - 1)
        .unwrap_or(i32::MAX)
        .saturating_mul(group.spacing as i32);
    slots
        .iter()
        .fold(gaps, |sum, s| sum.saturating_add(s.length))
        .saturating_add(2 * (border_of(group.background) + y))
        .min(MAX_LENGTH)
}

/// Longer than any bar, and short enough that places along one do not overflow.
const MAX_LENGTH: i32 = 1 << 24;

/// One item of the bar, in a group or not.
struct Slot {
    item: Item,
    frame: Frame,
    /// What it has across the bar.
    width: i32,
    /// Along the bar; meaningless for a taskbar.
    length: i32,
    /// Of the workspaces.
    indicator: Option<Indicator>,
}

/// An entry of `panel.items`: one item, or a group.
struct Entry<'a> {
    group: Option<&'a Group>,
    /// Its items, by their place on the bar.
    slots: std::ops::Range<usize>,
    /// The taskbar, which fills what the others leave.
    filler: bool,
}

/// Whether an item has a box of its own.
#[derive(Clone, Copy)]
enum Frame {
    Own,
    /// In a group: no box, and this behind it under the pointer.
    Member(Option<Background>),
}

impl Frame {
    /// The mark of the members of `group`, which lie `inset` within its box.
    fn member(group: &Group, inset: i32) -> Self {
        let outer = group.background.map_or(0, |b| b.radius);
        // No less round than the group is at that distance inside, which also keeps a mark
        // that fills the box within its curve.
        let inner = outer.saturating_sub(inset.max(0).unsigned_abs());
        Self::Member(group.mark.map(|mark| Background {
            radius: mark.radius.max(inner),
            ..mark
        }))
    }

    fn grouped(self) -> bool {
        matches!(self, Self::Member(_))
    }

    /// The box that takes room and is drawn at rest, of an item whose table says `background`.
    fn own(self, background: Option<Background>) -> Option<Background> {
        match self {
            Self::Own => background,
            Self::Member(_) => None,
        }
    }

    /// The box of a whole item of that `background`.
    fn push(self, scene: &mut Scene, background: Option<Background>, rect: Rect, state: State) {
        match self {
            Self::Own => push_box(scene, background, rect, state),
            Self::Member(mark) if state != State::Normal => push_box(scene, mark, rect, state),
            Self::Member(_) => {}
        }
    }
}

/// Along the bar, of any item but the taskbar and the workspaces.
fn item_length(
    config: &Config,
    axis: Axis,
    content: &Content<'_>,
    item: Item,
    frame: Frame,
    width: i32,
) -> i32 {
    match item {
        // Placed by `Indicator`, or filled with what is left.
        Item::Taskbar | Item::Workspaces | Item::Group(_) => 0,
        // In a group, one without lines takes no room.
        Item::Clock if frame.grouped() && content.clock.is_empty() => 0,
        Item::Clock => clock_length(config, axis, content, frame),
        Item::Launcher => Grid::launcher(config, axis, content.launcher.len(), frame, width).length,
        Item::Tray => Grid::tray(config, axis, content.tray.map(<[_]>::len), frame, width).length,
        Item::Battery => battery_length(config, axis, content, frame, width),
        Item::Volume | Item::MicrophoneInUse | Item::Brightness | Item::KeepAwake => {
            level(config, content, item, frame).map_or(0, |level| level.length(axis))
        }
        Item::KeyboardLayout => keyboard_layout_length(config, axis, content, frame),
        Item::Script(n) => script_length(config, axis, content, frame, n),
        Item::Media => content.media.map_or(0, |face| {
            caption_length(&media_style(config, frame), axis, face)
        }),
        Item::Buttons(n) => {
            Grid::launcher(config, axis, faces(content, n).len(), frame, width).length
        }
    }
}

/// What drawing an item needs beside its place.
struct Frames<'a> {
    config: &'a Config,
    content: &'a Content<'a>,
    axis: Axis,
    /// What the panel's padding leaves of the bar, and the whole of it, along and across.
    area: Rect,
    bounds: Rect,
}

impl Frames<'_> {
    /// The item `slot`, the `module`th of the bar, into `rect`, which a taskbar fills.
    fn draw(
        &self,
        (scene, targets): (&mut Scene, &mut Vec<Target>),
        slot: &Slot,
        module: usize,
        rect: Rect,
        state: &impl Fn(ItemId) -> State,
    ) {
        let &Self {
            config,
            content,
            axis,
            area,
            bounds,
        } = self;
        let (frame, length) = (slot.frame, slot.length);
        let id = |part| ItemId {
            module,
            group: 0,
            part,
        };
        // As far across as outside a group.
        let hit = |rect: Rect| {
            axis.turn(Rect {
                x: area.x,
                width: area.width,
                ..rect
            })
        };
        match slot.item {
            Item::Taskbar => {
                // The whole width of the bar, as in tint2.
                let wide = |hit: Rect| Rect {
                    x: bounds.x,
                    width: bounds.width,
                    ..hit
                };
                let Some(boxes) = content.boxes else {
                    let background = config.taskbar.background;
                    push_box(scene, background, axis.turn(rect), State::Normal);
                    let hits = draw_tasks(
                        scene,
                        config,
                        content,
                        (content.tasks, content.anchor),
                        rect,
                        |part| state(id(part)),
                    );
                    targets.extend(hits.into_iter().map(|(part, hit)| Target {
                        id: id(part),
                        rect: axis.turn(wide(hit)),
                    }));
                    return;
                };
                for (task_box, rect) in
                    boxes
                        .iter()
                        .zip(shares(rect, boxes.len(), config.panel.spacing))
                {
                    let id = |part| ItemId {
                        module,
                        group: task_box.workspace,
                        part,
                    };
                    let background = if task_box.current {
                        config.taskbar.current_background
                    } else {
                        config.taskbar.background
                    };
                    push_box(scene, background, axis.turn(rect), state(id(Part::Box)));
                    let hits = draw_tasks(
                        scene,
                        config,
                        content,
                        (&task_box.tasks, task_box.anchor),
                        rect,
                        |part| state(id(part)),
                    );
                    // The tasks first: the box is what is left.
                    targets.extend(hits.into_iter().chain([(Part::Box, rect)]).map(
                        |(part, hit)| Target {
                            id: id(part),
                            rect: axis.turn(wide(hit)),
                        },
                    ));
                }
            }
            Item::Launcher | Item::Buttons(_) => {
                let (cells, grid) = match slot.item {
                    Item::Buttons(n) => {
                        let cells = faces(content, n);
                        let grid = Grid::launcher(config, axis, cells.len(), frame, slot.width);
                        (cells, grid)
                    }
                    _ => {
                        let cells = content.launcher;
                        let grid = Grid::launcher(config, axis, cells.len(), frame, slot.width);
                        (cells, grid)
                    }
                };
                draw_cells(scene, config, axis, cells, (&grid, frame), rect, |index| {
                    state(id(Part::Entry(index)))
                });
                targets.extend((0..cells.len()).map(|index| {
                    let mut hit = grid.cell(index, rect);
                    // With one column, the whole width of the bar, as in tint2.
                    if grid.columns == 1 {
                        (hit.x, hit.width) = (bounds.x, bounds.width);
                    }
                    Target {
                        id: id(Part::Entry(index)),
                        rect: axis.turn(hit),
                    }
                }));
            }
            Item::Tray => {
                let count = content.tray.map(<[_]>::len);
                let tray = Grid::tray(config, axis, count, frame, slot.width);
                let Some(icons) = content.tray.filter(|_| length > 0) else {
                    return;
                };
                let background = config.tray.background;
                frame.push(scene, background, axis.turn(rect), State::Normal);
                for (index, icon) in icons.iter().enumerate() {
                    let cell = tray.cell(index, rect);
                    let id = id(Part::Tray(icon.key));
                    draw_tray_icon(scene, config, icon, axis.turn(cell), state(id));
                    let mut hit = cell;
                    if tray.columns == 1 {
                        (hit.x, hit.width) = (bounds.x, bounds.width);
                    }
                    let rect = axis.turn(hit);
                    targets.push(Target { id, rect });
                }
            }
            Item::Battery => {
                if length > 0 {
                    let id = id(Part::Entry(0));
                    let target = hit(rect);
                    let rect = axis.turn(rect);
                    let across = (slot.width, frame);
                    draw_battery(scene, config, axis, content, across, rect, state(id));
                    targets.push(Target { id, rect: target });
                }
            }
            Item::Volume | Item::MicrophoneInUse | Item::Brightness | Item::KeepAwake => {
                if let Some(level) = level(config, content, slot.item, frame)
                    && length > 0
                {
                    let id = id(Part::Entry(0));
                    let target = hit(rect);
                    let rect = axis.turn(rect);
                    level.draw(scene, axis, rect, state(id));
                    targets.push(Target { id, rect: target });
                }
            }
            Item::Workspaces => {
                let from = (config, content);
                if let Some(indicator) = &slot.indicator
                    && length > 0
                {
                    let at = (module, rect, bounds);
                    indicator.draw(scene, targets, from, at, state);
                }
            }
            Item::KeyboardLayout => {
                if length > 0 {
                    let id = id(Part::Entry(0));
                    let target = hit(rect);
                    let rect = axis.turn(rect);
                    draw_keyboard_layout(scene, config, axis, content, frame, rect, state(id));
                    targets.push(Target { id, rect: target });
                }
            }
            Item::Script(n) => {
                if length > 0 {
                    let id = id(Part::Entry(0));
                    let target = hit(rect);
                    let rect = axis.turn(rect);
                    let script = (frame, n);
                    draw_script(scene, config, axis, content, script, rect, state(id));
                    targets.push(Target { id, rect: target });
                }
            }
            Item::Media => {
                if let Some(face) = content.media
                    && length > 0
                {
                    let id = id(Part::Entry(0));
                    let target = hit(rect);
                    let rect = axis.turn(rect);
                    let style = media_style(config, frame);
                    let look = effect(config, state(id));
                    draw_caption(scene, &style, axis, face, rect, (state(id), look));
                    targets.push(Target { id, rect: target });
                }
            }
            Item::Clock => {
                if frame.grouped() && length == 0 {
                    return;
                }
                let id = id(Part::Entry(0));
                let target = hit(rect);
                let rect = axis.turn(rect);
                draw_clock(scene, config, axis, content, frame, rect, state(id));
                targets.push(Target { id, rect: target });
            }
            // Its members are drawn in its place.
            Item::Group(_) => {}
        }
    }
}

/// Moves `top` past an item of `length`; an empty one takes no spacing.
fn continue_below(top: &mut i32, length: i32, spacing: u32) {
    if length > 0 {
        let next = top.saturating_add(length).saturating_add(spacing as i32);
        *top = next.min(MAX_LENGTH);
    }
}

/// `rect` cut into `count` equal rows, `spacing` apart, the first ones taking what is left over,
/// as tint2 does.
fn shares(rect: Rect, count: usize, spacing: u32) -> impl Iterator<Item = Rect> {
    let count = i32::try_from(count).unwrap_or(i32::MAX).max(1);
    let spacing = spacing as i32;
    let room = rect
        .height
        .saturating_sub((count - 1).saturating_mul(spacing))
        .max(0);
    let (height, rest) = (room / count, room % count);
    (0..count).map(move |n| Rect {
        y: rect.y + n * (height + spacing) + n.min(rest),
        height: height + i32::from(n < rest),
        ..rect
    })
}

fn border_of(background: Option<Background>) -> i32 {
    background.map_or(0, |b| b.border_width as i32)
}

fn push_box(scene: &mut Scene, background: Option<Background>, rect: Rect, state: State) {
    if let Some(background) = background {
        scene.push(Op::Box {
            rect,
            paint: background.paint(state),
            border_width: background.border_width,
            radius: background.radius,
        });
    }
}

/// Icons in rows across the bar, as tint2 arranges them on a panel. In the bar's frame.
struct Grid {
    size: i32,
    columns: i32,
    /// From the left and top of the item to the first icon.
    offset: (i32, i32),
    spacing: i32,
    /// Of the whole item; zero without icons.
    length: i32,
}

impl Grid {
    /// Nothing at all without icons.
    fn launcher(config: &Config, axis: Axis, count: usize, frame: Frame, width: i32) -> Self {
        let launcher = &config.launcher;
        let grid = Self::new(
            count,
            width,
            launcher.icon_size,
            border_of(frame.own(launcher.background)),
            axis.across_along(launcher.padding),
            launcher.spacing,
        );
        if count == 0 || grid.size == 0 {
            return Self { length: 0, ..grid };
        }
        grid
    }

    /// An empty tray keeps its box, as tint2's does, but takes no room in a group; without a
    /// bus there is none.
    fn tray(config: &Config, axis: Axis, count: Option<usize>, frame: Frame, width: i32) -> Self {
        let tray = &config.tray;
        let grid = Self::new(
            count.unwrap_or(0),
            width,
            tray.icon_size,
            border_of(frame.own(tray.background)),
            axis.across_along(tray.padding),
            tray.spacing,
        );
        if count.is_none() || frame.grouped() && count == Some(0) {
            return Self { length: 0, ..grid };
        }
        grid
    }

    fn new(
        count: usize,
        width: i32,
        icon_size: u32,
        border: i32,
        padding: [u32; 2],
        spacing: u32,
    ) -> Self {
        let [x, y] = padding.map(|p| p as i32);
        let spacing = spacing as i32;
        let inner = width - 2 * (border + x);
        let size = inner.min(icon_size as i32).max(0);
        let columns = ((inner + spacing) / (size + spacing).max(1)).max(1);
        // What is left over is split, the smaller half on the left.
        let margin = (inner - (columns - 1) * (size + spacing) - size).max(0);
        let rows = i32::try_from(count)
            .unwrap_or(i32::MAX)
            .saturating_add(columns - 1)
            / columns;
        let length = rows
            .saturating_mul(size + spacing)
            .saturating_add(2 * (border + y) - spacing)
            .max(0);
        Self {
            size,
            columns,
            offset: (border + x + margin / 2, border + y),
            spacing,
            length,
        }
    }

    fn cell(&self, index: usize, item: Rect) -> Rect {
        let index = i32::try_from(index).unwrap_or(i32::MAX);
        let step = self.size + self.spacing;
        Rect {
            x: item.x + self.offset.0 + index % self.columns * step,
            y: (item.y + self.offset.1).saturating_add((index / self.columns).saturating_mul(step)),
            width: self.size,
            height: self.size,
        }
    }
}

/// The grid of the workspace indicator, in the bar's frame.
struct Indicator {
    axis: Axis,
    frame: Frame,
    grid: Option<CellGrid>,
    /// Border and padding, across and along.
    inset: (i32, i32),
    /// Of the whole item; zero without cells.
    length: i32,
}

/// The widest that a name makes a cell.
const MAX_NAME_CELL: i32 = 120;

impl Indicator {
    /// With cells for `room` along the bar, border and padding included.
    fn new(
        config: &Config,
        axis: Axis,
        content: &Content<'_>,
        frame: Frame,
        width: i32,
        room: i32,
    ) -> Self {
        let table = &config.workspaces;
        let border = border_of(frame.own(table.background));
        let [x, y] = axis.across_along(table.padding).map(|p| border + p as i32);
        let [mut cell_width, cell_height] = table.cell_size.map(|s| s as i32);
        if table.label == Label::Name {
            let widest = content.advances.labels.iter().copied().max().unwrap_or(0);
            cell_width = widest.saturating_add(4).min(MAX_NAME_CELL).max(cell_width);
        }
        // A cell with a label does not get too low for it.
        let lowest = match table.label {
            Label::None => MIN_CELL,
            _ => content.workspace_metrics.ascent.max(MIN_CELL),
        };
        let [cell_across, cell_along] = if axis.horizontal {
            [cell_height, cell_width]
        } else {
            [cell_width, cell_height]
        };
        let [min_across, min_along] = if axis.horizontal {
            [lowest, MIN_CELL]
        } else {
            [MIN_CELL, lowest]
        };
        let grid = CellGrid::new(Room {
            horizontal: axis.horizontal,
            count: content.workspaces.len(),
            current: content
                .workspaces
                .iter()
                .position(|c| c.current)
                .unwrap_or(0),
            rows: table.rows,
            columns: table.columns,
            across: width - 2 * x,
            along: (room - 2 * y).max(1),
            cell_across,
            cell_along,
            min_across,
            min_along,
            spacing: table.spacing as i32,
        });
        Self {
            axis,
            frame,
            grid,
            inset: (x, y),
            length: grid.map_or(0, |g| g.size().1.saturating_add(2 * y)),
        }
    }

    /// Into `rect` of a bar of `bounds`. A target per cell, then one for the whole item, so
    /// that the wheel works between them.
    fn draw(
        &self,
        scene: &mut Scene,
        targets: &mut Vec<Target>,
        (config, content): (&Config, &Content<'_>),
        (module, rect, bounds): (usize, Rect, Rect),
        state: &impl Fn(ItemId) -> State,
    ) {
        let Some(grid) = &self.grid else {
            return;
        };
        let table = &config.workspaces;
        let axis = self.axis;
        let drawn = axis.turn(rect);
        self.frame
            .push(scene, table.background, drawn, State::Normal);
        let left = rect.x + self.inset.0 + (rect.width - 2 * self.inset.0 - grid.size().0) / 2;
        let wide = |hit: Rect| Rect {
            x: bounds.x,
            width: bounds.width,
            ..hit
        };
        for (index, cell) in content.workspaces.iter().enumerate() {
            let Some((across, along)) = grid.cell(index) else {
                continue;
            };
            let place = Rect {
                x: left + across,
                y: rect.y + self.inset.1 + along,
                width: grid.cell_across,
                height: grid.cell_along,
            };
            let id = ItemId {
                module,
                group: cell.workspace,
                part: Part::Box,
            };
            let background = if cell.current {
                table.current_background
            } else {
                table.cell_background
            };
            let drawn = axis.turn(place);
            push_box(scene, background, drawn, state(id));
            let metrics = content.workspace_metrics;
            // A cell lower than the text would only show parts of it.
            if !cell.label.is_empty() && drawn.height >= metrics.ascent {
                let advance = content.advances.labels.get(index).copied().unwrap_or(0);
                // A label too wide shows its start.
                let (rect, align) = if advance > drawn.width {
                    (drawn.inset(border_of(background), 0), Align::Left)
                } else {
                    (drawn, Align::Center)
                };
                scene.push(Op::Text {
                    rect,
                    text: cell.label.clone(),
                    font: table.font.clone(),
                    color: table.color,
                    align,
                    baseline: (rect.height - metrics.height) / 2 + metrics.ascent,
                });
            }
            if cell.occupied && table.mark_occupied {
                let width = (drawn.width / 2).clamp(1, 8);
                scene.push(Op::Box {
                    rect: Rect {
                        x: drawn.x + (drawn.width - width) / 2,
                        y: drawn.y + (drawn.height - 3).max(0),
                        width,
                        height: 2.min(drawn.height),
                    },
                    paint: Paint {
                        fill: table.mark_color,
                        border: table.mark_color,
                    },
                    border_width: 0,
                    radius: 0,
                });
            }
            let hit = if grid.across == 1 { wide(place) } else { place };
            targets.push(Target {
                id,
                rect: axis.turn(hit),
            });
        }
        targets.push(Target {
            id: ItemId {
                module,
                group: 0,
                part: Part::Entry(0),
            },
            rect: axis.turn(wide(rect)),
        });
    }
}

/// The cells of the box of buttons `n`.
fn faces<'a>(content: &Content<'a>, n: usize) -> &'a [Face] {
    content.buttons.get(n).map_or(&[], Vec::as_slice)
}

/// The launcher and the boxes of buttons look alike.
fn draw_cells(
    scene: &mut Scene,
    config: &Config,
    axis: Axis,
    faces: &[Face],
    (grid, frame): (&Grid, Frame),
    rect: Rect,
    state: impl Fn(usize) -> State,
) {
    if grid.length == 0 {
        return;
    }
    frame.push(
        scene,
        config.launcher.background,
        axis.turn(rect),
        State::Normal,
    );
    for (index, face) in faces.iter().enumerate() {
        let cell = axis.turn(grid.cell(index, rect));
        let state = state(index);
        push_box(scene, config.launcher.icon_background, cell, state);
        match face {
            Face::Icon(name) => scene.push(Op::Icon {
                rect: cell,
                name: Rc::clone(name),
                adjust: [config.launcher.icon_asb, effect(config, state)],
                color: config.panel.symbolic_icon_color,
            }),
            Face::Glyph {
                text,
                font,
                color,
                metrics,
            } => {
                // As the pointer changes an icon.
                let mut rgba = [color.r, color.g, color.b, color.a];
                effect(config, state).apply(&mut rgba);
                let [r, g, b, a] = rgba;
                scene.push(Op::Text {
                    rect: cell,
                    text: text.clone(),
                    font: font.clone(),
                    color: Color { r, g, b, a },
                    align: Align::Center,
                    baseline: (cell.height - metrics.height) / 2 + metrics.ascent,
                });
            }
        }
    }
}

fn draw_tray_icon(scene: &mut Scene, config: &Config, icon: &TrayIcon, cell: Rect, state: State) {
    if cell.width == 0 {
        return;
    }
    push_box(scene, config.tray.icon_background, cell, state);
    let adjust = [config.tray.icon_asb, Asb::IDENTITY];
    scene.push(Op::Image {
        rect: cell,
        picture: icon.picture.clone(),
        adjust,
        color: config.panel.symbolic_icon_color,
    });
    if let Some(overlay) = &icon.overlay {
        let (width, height) = (cell.width / 2, cell.height / 2);
        scene.push(Op::Image {
            rect: Rect {
                x: cell.x + cell.width - width,
                y: cell.y + cell.height - height,
                width,
                height,
            },
            picture: overlay.clone(),
            adjust,
            color: config.panel.symbolic_icon_color,
        });
    }
}

/// Where the tasks go along the box, and which of them.
#[derive(Debug, PartialEq)]
struct Cells {
    /// The tasks shown.
    first: usize,
    count: usize,
    /// Start and length of each, then of the cell for the rest.
    tasks: Vec<(i32, i32)>,
    more: Option<(i32, i32)>,
}

impl Cells {
    /// tint2's arrangement while the cells are at least `min` high: all of `max`, or else the
    /// space shared evenly, the first cells taking what is left over. Then pages of `min`, the
    /// one with the task at `anchor`, and a last cell for the rest, at least `rest_min` long.
    fn new(
        count: usize,
        anchor: usize,
        free: i32,
        spacing: i32,
        (min, max): (i32, i32),
        rest_min: i32,
    ) -> Self {
        let n = i32::try_from(count).unwrap_or(i32::MAX);
        let max = max.max(1);
        let min = min.clamp(1, max);
        let fits = (free.max(0).saturating_add(spacing)) / (min + spacing);
        // A cell for the rest that needs more than the smallest one is set aside first.
        let aside = free.saturating_sub(rest_min.saturating_add(spacing));
        let beside = aside.saturating_add(spacing) / (min + spacing);
        let wide = n > fits && rest_min > min && beside > 0;
        // Cells that share the space, and how many of them hold tasks.
        let (cells, page) = if wide {
            (beside, beside)
        } else if n <= fits {
            (n, n)
        } else {
            (fits, if fits > 1 { fits - 1 } else { fits })
        };
        if cells <= 0 {
            return Self {
                first: 0,
                count: 0,
                tasks: Vec::new(),
                more: None,
            };
        }
        let shared = if wide { aside } else { free };
        let room = shared - (cells - 1) * spacing;
        let (mut height, mut rest) = (room / cells, room % cells);
        if height >= max {
            (height, rest) = (max, 0);
        }
        let mut top = 0;
        let mut places: Vec<(i32, i32)> = (0..cells)
            .map(|i| {
                let place = (top, height + i32::from(i < rest));
                top += place.1 + spacing;
                place
            })
            .collect();
        let page = page as usize;
        let first = anchor.min(count.saturating_sub(1)) / page * page;
        let shown = page.min(count - first);
        let more = if wide {
            (count > shown).then_some((top, rest_min))
        } else {
            (count > shown && places.len() > page).then(|| places[page])
        };
        places.truncate(shown);
        Self {
            first,
            count: shown,
            tasks: places,
            more,
        }
    }
}

/// Draws the tasks into `rect`; returns what each cell stands for and where it is.
fn draw_tasks(
    scene: &mut Scene,
    config: &Config,
    content: &Content<'_>,
    (tasks, anchor): (&[Task], Option<u64>),
    rect: Rect,
    state: impl Fn(Part) -> State,
) -> Vec<(Part, Rect)> {
    let taskbar = &config.taskbar;
    let border = border_of(taskbar.background);
    let axis = Axis {
        horizontal: content.edge.horizontal(),
    };
    let [x, y] = axis.across_along(taskbar.padding).map(|p| p as i32);
    let inner = rect.inset(border + x, border + y);
    let anchor = tasks
        .iter()
        .position(|t| Some(t.window) == anchor)
        .unwrap_or(0);
    // Along a vertical bar, a count of hidden tasks fits whatever the cell is.
    let digits = tasks.len().checked_ilog10().map_or(1, |d| d + 1) as i32;
    let rest_min = if axis.horizontal {
        // The sign, the digits and a pixel at each side.
        content.advances.digit.saturating_mul(digits + 1) + 2
    } else {
        0
    };
    let cells = Cells::new(
        tasks.len(),
        anchor,
        inner.height,
        taskbar.spacing as i32,
        (taskbar.task_min_size as i32, taskbar.task_size as i32),
        rest_min,
    );
    if inner.width == 0 {
        return Vec::new();
    }
    let place = |(top, height): (i32, i32)| Rect {
        y: inner.y + top,
        height,
        ..inner
    };
    // One border for all states, so that focus moves no icon.
    let edge = border_of(taskbar.task_background);
    let full = (taskbar.task_size as i32).min(inner.width) - 2 * edge;
    let mut hits = Vec::new();
    for (task, at) in tasks.iter().skip(cells.first).zip(&cells.tasks) {
        let cell = place(*at);
        let part = Part::Window(task.window);
        let state = state(part);
        let (background, asb) = match task.state {
            TaskState::Normal => (taskbar.task_background, taskbar.icon_asb),
            TaskState::Active => (taskbar.active_background, taskbar.active_icon_asb),
            TaskState::Minimized => (taskbar.minimized_background, taskbar.minimized_icon_asb),
        };
        push_box(scene, background, axis.turn(cell), state);
        let size = (full.min(cell.height - 2 * edge)).max(0);
        if size > 0 {
            // At tint2's place when full size; a smaller one keeps the same centre. Where the
            // bar leaves more room than that, the icon is in the middle of it.
            let left = edge + taskbar.task_padding as i32 + (full - size) / 2;
            let left = left.max((cell.width - size) / 2);
            let left = left.min(cell.width - edge - size).max(0);
            scene.push(Op::Icon {
                rect: axis.turn(Rect {
                    x: cell.x + left,
                    y: cell.y + (cell.height - size) / 2,
                    width: size,
                    height: size,
                }),
                name: Rc::clone(&task.icon),
                adjust: [asb, effect(config, state)],
                color: config.panel.symbolic_icon_color,
            });
        }
        hits.push((part, cell));
    }
    let next = if cells.first + cells.count < tasks.len() {
        cells.first + cells.count
    } else {
        0
    };
    if let (Some(at), Some(task)) = (cells.more, tasks.get(next)) {
        let cell = place(at);
        let part = Part::More(task.window);
        let drawn = axis.turn(cell);
        push_box(scene, taskbar.task_background, drawn, state(part));
        if let Some(line) = config.clock.lines.first() {
            let metrics = content.more_metrics;
            scene.push(Op::Text {
                rect: drawn,
                text: format!("+{}", tasks.len() - cells.count),
                font: line.font.clone(),
                color: config.clock.color,
                align: Align::Center,
                baseline: (drawn.height - metrics.height) / 2 + metrics.ascent,
            });
        }
        hits.push((part, cell));
    }
    hits
}

/// The adjustment of an icon for the pointer.
fn effect(config: &Config, state: State) -> Asb {
    match state {
        State::Normal => Asb::IDENTITY,
        State::Hover => config.panel.hover_icon_asb,
        State::Pressed => config.panel.pressed_icon_asb,
    }
}

/// The length of an item with `content` along a horizontal bar.
fn across_text(content: i32, padding: [u32; 2], background: Option<Background>) -> i32 {
    content + 2 * (padding[0] as i32 + border_of(background) + TEXT_MARGIN)
}

/// The inside of a text item of a horizontal bar.
fn text_inner(rect: Rect, padding: [u32; 2], background: Option<Background>) -> Rect {
    let border = border_of(background);
    let [x, y] = padding.map(|p| p as i32);
    rect.inset(border + x + TEXT_MARGIN, border + y)
}

/// A line of `height` in the middle of the height of `rect`.
fn middle(rect: Rect, height: i32) -> Rect {
    Rect {
        y: rect.y + (rect.height - height) / 2,
        height,
        ..rect
    }
}

/// The room of a glyph in a horizontal bar: at least square, so that a symbol drawn in its place
/// is no smaller, and another level moves nothing.
fn slot(advance: i32, metrics: LineMetrics) -> i32 {
    advance.max(metrics.height)
}

/// The battery's mark as the configuration turns it.
struct BatteryMark {
    mark: Mark,
    color: Color,
    /// Width and height of a drawn one on its side.
    lying: Option<(i32, i32)>,
}

/// `across` is the room that the bar has for it, its thickness inside the panel's padding.
fn battery_mark(
    config: &Config,
    axis: Axis,
    content: &Content<'_>,
    (across, frame): (i32, Frame),
) -> Option<BatteryMark> {
    let battery = &config.battery;
    let (mark, color) = content.battery.as_ref()?;
    let drawn = match mark {
        Mark::Symbol(symbol) if battery.orientation == Orientation::Horizontal => *symbol,
        _ => {
            return Some(BatteryMark {
                mark: mark.clone(),
                color: *color,
                lying: None,
            });
        }
    };
    let border = border_of(frame.own(battery.background));
    let [x, y] = battery.padding.map(|p| p as i32);
    let room = if axis.horizontal {
        (i32::MAX, across - 2 * (border + y))
    } else {
        (across - 2 * (border + x), i32::MAX)
    };
    let size = symbols::lying_size(content.battery_metrics.height, room);
    Some(BatteryMark {
        mark: Mark::Symbol(drawn.lying()),
        color: *color,
        lying: Some(size),
    })
}

fn battery_length(
    config: &Config,
    axis: Axis,
    content: &Content<'_>,
    frame: Frame,
    across: i32,
) -> i32 {
    let battery = &config.battery;
    let mark = battery_mark(config, axis, content, (across, frame));
    let Some(BatteryMark { lying, .. }) = mark else {
        return 0;
    };
    let background = frame.own(battery.background);
    let around = 2 * (battery.padding[1] as i32 + border_of(background));
    if let Some((width, height)) = lying {
        return if axis.horizontal {
            across_text(width, battery.padding, background)
        } else {
            height + around
        };
    }
    if axis.horizontal {
        let glyph = slot(content.advances.battery, content.battery_metrics);
        return across_text(glyph, battery.padding, background);
    }
    content.battery_metrics.height + around
}

/// One line of text in a box.
fn keyboard_layout_length(config: &Config, axis: Axis, content: &Content<'_>, frame: Frame) -> i32 {
    let table = &config.keyboard_layout;
    let background = frame.own(table.background);
    if content.keyboard_layout.is_none() {
        return 0;
    }
    if axis.horizontal {
        let width = content.advances.keyboard_layout;
        return across_text(width, table.padding, background);
    }
    content.keyboard_layout_metrics.height + 2 * (table.padding[1] as i32 + border_of(background))
}

fn draw_keyboard_layout(
    scene: &mut Scene,
    config: &Config,
    axis: Axis,
    content: &Content<'_>,
    frame: Frame,
    rect: Rect,
    state: State,
) {
    let table = &config.keyboard_layout;
    let background = frame.own(table.background);
    let Some(text) = content.keyboard_layout else {
        return;
    };
    let metrics = content.keyboard_layout_metrics;
    frame.push(scene, table.background, rect, state);
    let inner = if axis.horizontal {
        middle(text_inner(rect, table.padding, background), metrics.height)
    } else {
        let border = border_of(background);
        let [x, y] = table.padding.map(|p| p as i32);
        rect.inset(border + x, border + y)
    };
    scene.push(Op::Text {
        rect: inner,
        text: text.to_owned(),
        font: table.font.clone(),
        color: table.color,
        align: Align::Center,
        baseline: metrics.ascent,
    });
}

fn draw_battery(
    scene: &mut Scene,
    config: &Config,
    axis: Axis,
    content: &Content<'_>,
    (across, frame): (i32, Frame),
    rect: Rect,
    state: State,
) {
    let battery = &config.battery;
    let background = frame.own(battery.background);
    let mark = battery_mark(config, axis, content, (across, frame));
    let Some(BatteryMark { mark, color, lying }) = mark else {
        return;
    };
    frame.push(scene, battery.background, rect, state);
    let inner = if axis.horizontal {
        let inner = text_inner(rect, battery.padding, background);
        let line = content.battery_metrics.height;
        middle(inner, lying.map_or(line, |(_, height)| height))
    } else {
        let border = border_of(background);
        let [x, y] = battery.padding.map(|p| p as i32);
        rect.inset(border + x, border + y)
    };
    scene.push(mark_op(
        &mark,
        inner,
        &battery.font,
        color,
        content.battery_metrics,
    ));
}

/// The number stands under the glyph in a vertical bar, and beside it in a horizontal one.
/// A glyph with a number under it, or beside it in a horizontal bar, and how its table draws it.
struct Level<'a> {
    face: &'a VolumeFace,
    metrics: [LineMetrics; 2],
    advances: [i32; 2],
    frame: Frame,
    /// Of its table; [`Level::own`] is what it has.
    background: Option<Background>,
    padding: [u32; 2],
    font: &'a Font,
    percentage_font: &'a Font,
}

fn level<'a>(
    config: &'a Config,
    content: &Content<'a>,
    item: Item,
    frame: Frame,
) -> Option<Level<'a>> {
    let level = match item {
        Item::Volume => Level {
            face: content.volume?,
            metrics: content.volume_metrics,
            advances: content.advances.volume,
            frame,
            background: config.volume.background,
            padding: config.volume.padding,
            font: &config.volume.font,
            percentage_font: &config.volume.percentage_font,
        },
        Item::MicrophoneInUse => {
            let table = &config.microphone_in_use;
            Level {
                face: content.microphone?,
                metrics: content.microphone_metrics,
                advances: content.advances.microphone,
                frame,
                background: table.background,
                padding: table.padding,
                font: &table.font,
                percentage_font: &table.font,
            }
        }
        Item::Brightness => Level {
            face: content.brightness?,
            metrics: content.brightness_metrics,
            advances: content.advances.brightness,
            frame,
            background: config.brightness.background,
            padding: config.brightness.padding,
            font: &config.brightness.font,
            percentage_font: &config.brightness.percentage_font,
        },
        Item::KeepAwake => {
            let (face, on) = content.keep_awake?;
            let table = &config.keep_awake;
            Level {
                face,
                metrics: content.keep_awake_metrics,
                advances: content.advances.keep_awake,
                frame,
                background: if on {
                    table.active_background
                } else {
                    table.background
                },
                padding: table.padding,
                font: &table.font,
                percentage_font: &table.font,
            }
        }
        _ => return None,
    };
    Some(Level { frame, ..level })
}

impl Level<'_> {
    fn own(&self) -> Option<Background> {
        self.frame.own(self.background)
    }

    fn length(&self, axis: Axis) -> i32 {
        let [glyph, percentage] = self.metrics;
        let number = self.face.percentage.as_ref();
        if axis.horizontal {
            let text = number.map_or(0, |_| self.advances[1]);
            let glyph = slot(self.advances[0], glyph);
            return across_text(glyph + text, self.padding, self.own());
        }
        let text = number.map_or(0, |_| percentage.height);
        glyph.height + text + 2 * (self.padding[1] as i32 + border_of(self.own()))
    }

    fn draw(&self, scene: &mut Scene, axis: Axis, rect: Rect, state: State) {
        self.frame.push(scene, self.background, rect, state);
        let [glyph, percentage] = self.metrics;
        let (top, below) = if axis.horizontal {
            let inner = text_inner(rect, self.padding, self.own());
            let width = slot(self.advances[0], glyph);
            let top = Rect {
                width,
                ..middle(inner, glyph.height)
            };
            let beside = Rect {
                x: inner.x + width,
                width: (inner.width - width).max(0),
                ..middle(inner, percentage.height)
            };
            (top, beside)
        } else {
            let border = border_of(self.own());
            let [x, y] = self.padding.map(|p| p as i32);
            let inner = rect.inset(border + x, border + y);
            let top = Rect {
                height: glyph.height,
                ..inner
            };
            let below = Rect {
                y: inner.y + glyph.height,
                height: percentage.height,
                ..inner
            };
            (top, below)
        };
        let face = self.face;
        scene.push(mark_op(&face.mark, top, self.font, face.color, glyph));
        if let Some(text) = &face.percentage {
            scene.push(Op::Text {
                rect: below,
                text: text.clone(),
                font: self.percentage_font.clone(),
                color: face.color,
                align: Align::Center,
                baseline: percentage.ascent,
            });
        }
    }
}

/// How the table of an item draws its picture and text.
struct Caption<'a> {
    frame: Frame,
    /// Of its table; [`Caption::own`] is what it has.
    background: Option<Background>,
    padding: [u32; 2],
    icon_size: u32,
    font: &'a Font,
    glyph_font: &'a Font,
}

impl Caption<'_> {
    fn own(&self) -> Option<Background> {
        self.frame.own(self.background)
    }
}

/// The face of the script item `n`, and how its table draws it.
fn script<'a>(
    config: &'a Config,
    content: &'a Content<'_>,
    (frame, n): (Frame, usize),
) -> Option<(&'a ScriptFace, Caption<'a>)> {
    let face = content.scripts.get(n)?.as_ref()?;
    let table = config.scripts.get(config.script_items.get(n)?)?;
    let style = Caption {
        frame,
        background: table.background,
        padding: table.padding,
        icon_size: table.icon_size,
        font: &table.font,
        glyph_font: &table.glyph_font,
    };
    Some((face, style))
}

fn media_style(config: &Config, frame: Frame) -> Caption<'_> {
    let table = &config.media;
    Caption {
        frame,
        background: table.background,
        padding: table.padding,
        icon_size: 0,
        font: &table.font,
        glyph_font: &table.glyph_font,
    }
}

/// The size of a picture: across and along a vertical bar.
fn mark_size(face: &ScriptFace, style: &Caption<'_>) -> [i32; 2] {
    let glyph = face.metrics[0];
    match face.mark {
        None => [0, 0],
        Some(ScriptMark::Icon(_)) => [style.icon_size as i32; 2],
        Some(ScriptMark::Glyph(_) | ScriptMark::Symbol(_)) => {
            [slot(face.advances[0], glyph), glyph.height]
        }
    }
}

/// The text stands under the picture in a vertical bar, and beside it in a horizontal one.
fn caption_length(style: &Caption<'_>, axis: Axis, face: &ScriptFace) -> i32 {
    let [width, height] = mark_size(face, style);
    if axis.horizontal {
        let gap = if width > 0 && !face.lines.is_empty() {
            SCRIPT_GAP
        } else {
            0
        };
        let text = face.advances[1];
        return across_text(width + gap + text, style.padding, style.own());
    }
    let text = face.metrics[1].height * face.lines.len() as i32;
    height + text + 2 * (style.padding[1] as i32 + border_of(style.own()))
}

fn script_length(
    config: &Config,
    axis: Axis,
    content: &Content<'_>,
    frame: Frame,
    n: usize,
) -> i32 {
    script(config, content, (frame, n))
        .map_or(0, |(face, style)| caption_length(&style, axis, face))
}

fn draw_script(
    scene: &mut Scene,
    config: &Config,
    axis: Axis,
    content: &Content<'_>,
    script_item: (Frame, usize),
    rect: Rect,
    state: State,
) {
    if let Some((face, style)) = script(config, content, script_item) {
        let look = effect(config, state);
        draw_caption(scene, &style, axis, face, rect, (state, look));
    }
}

/// `look` is what the pointer's `state` does to an icon.
fn draw_caption(
    scene: &mut Scene,
    style: &Caption<'_>,
    axis: Axis,
    face: &ScriptFace,
    rect: Rect,
    (state, look): (State, Asb),
) {
    style.frame.push(scene, style.background, rect, state);
    let [width, height] = mark_size(face, style);
    let text = face.metrics[1];
    let (picture, mut line) = if axis.horizontal {
        let inner = text_inner(rect, style.padding, style.own());
        let picture = Rect {
            width,
            ..middle(inner, height)
        };
        let gap = if width > 0 { SCRIPT_GAP } else { 0 };
        let beside = Rect {
            x: inner.x + width + gap,
            width: (inner.width - width - gap).max(0),
            ..middle(inner, text.height)
        };
        (picture, beside)
    } else {
        let border = border_of(style.own());
        let [x, y] = style.padding.map(|p| p as i32);
        let inner = rect.inset(border + x, border + y);
        let picture = Rect {
            x: inner.x + (inner.width - width) / 2,
            y: inner.y,
            width,
            height,
        };
        let below = Rect {
            y: inner.y + height,
            height: text.height,
            ..inner
        };
        (picture, below)
    };
    match &face.mark {
        None => {}
        Some(ScriptMark::Icon(name)) => scene.push(Op::Icon {
            rect: picture,
            name: Rc::clone(name),
            adjust: [Asb::IDENTITY, look],
            color: face.color,
        }),
        Some(ScriptMark::Glyph(glyph)) => scene.push(Op::Text {
            rect: picture,
            text: glyph.clone(),
            font: style.glyph_font.clone(),
            color: face.color,
            align: Align::Center,
            baseline: face.metrics[0].ascent,
        }),
        Some(ScriptMark::Symbol(symbol)) => scene.push(Op::Symbol {
            rect: picture,
            symbol: *symbol,
            color: face.color,
        }),
    }
    for words in &face.lines {
        scene.push(Op::Text {
            rect: line,
            text: words.clone(),
            font: style.font.clone(),
            color: face.color,
            align: Align::Center,
            baseline: text.ascent,
        });
        line.y += text.height;
    }
}

/// A glyph on its line, or a symbol in the same place.
fn mark_op(mark: &Mark, rect: Rect, font: &Font, color: Color, metrics: LineMetrics) -> Op {
    match mark {
        Mark::Glyph(text) => Op::Text {
            rect,
            text: text.clone(),
            font: font.clone(),
            color,
            align: Align::Center,
            baseline: metrics.ascent,
        },
        Mark::Symbol(symbol) => Op::Symbol {
            rect,
            symbol: *symbol,
            color,
        },
    }
}

fn clock_height(config: &Config, content: &Content<'_>) -> i32 {
    let text: i32 = content.clock_metrics.iter().map(|m| m.height).sum();
    let gaps = config.clock.spacing as i32 * (content.clock_metrics.len() as i32 - 1).max(0);
    text + gaps
}

fn clock_length(config: &Config, axis: Axis, content: &Content<'_>, frame: Frame) -> i32 {
    let clock = &config.clock;
    let background = frame.own(clock.background);
    if axis.horizontal {
        return across_text(content.advances.clock, clock.padding, background);
    }
    clock_height(config, content) + 2 * (clock.padding[1] as i32 + border_of(background))
}

fn draw_clock(
    scene: &mut Scene,
    config: &Config,
    axis: Axis,
    content: &Content<'_>,
    frame: Frame,
    rect: Rect,
    state: State,
) {
    let clock = &config.clock;
    let background = frame.own(clock.background);
    frame.push(scene, clock.background, rect, state);
    let inner = if axis.horizontal {
        let inner = text_inner(rect, clock.padding, background);
        middle(inner, clock_height(config, content))
    } else {
        let border = border_of(background);
        let [x, y] = clock.padding.map(|p| p as i32);
        rect.inset(border + x, border + y)
    };
    let mut top = inner.y;
    let configured = clock.lines_for(content.edge);
    for (n, (text, metrics)) in content.clock.iter().zip(content.clock_metrics).enumerate() {
        let Some(font) = content
            .clock_fonts
            .map_or_else(|| configured.get(n).map(|l| &l.font), |fonts| fonts.get(n))
        else {
            break;
        };
        scene.push(Op::Text {
            rect: Rect {
                y: top,
                height: metrics.height,
                ..inner
            },
            text: text.clone(),
            font: font.clone(),
            color: clock.color,
            align: Align::Center,
            baseline: metrics.ascent,
        });
        top += metrics.height + clock.spacing as i32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const METRICS: [LineMetrics; 2] = [
        LineMetrics {
            ascent: 9,
            height: 11,
        },
        LineMetrics {
            ascent: 12,
            height: 15,
        },
    ];

    fn empty() -> Content<'static> {
        Content {
            edge: Edge::Left,
            advances: Advances::default(),
            launcher: &[],
            buttons: &[],
            clock: &[],
            clock_metrics: &[],
            clock_fonts: None,
            tasks: &[],
            boxes: None,
            tray: None,
            battery: None,
            battery_metrics: METRICS[1],
            volume: None,
            volume_metrics: Default::default(),
            microphone: None,
            microphone_metrics: Default::default(),
            brightness: None,
            brightness_metrics: Default::default(),
            keep_awake: None,
            keep_awake_metrics: Default::default(),
            keyboard_layout: None,
            keyboard_layout_metrics: Default::default(),
            workspaces: &[],
            workspace_metrics: METRICS[0],
            scripts: &[],
            media: None,
            anchor: None,
            more_metrics: METRICS[0],
        }
    }

    fn build(config: &Config, state: State) -> (Scene, Vec<Target>) {
        let content = Content {
            launcher: &[],
            buttons: &[],
            clock: &["23 Dec".to_owned(), "18:42".to_owned()],
            clock_metrics: &METRICS,
            ..empty()
        };
        layout(config, &content, (42, 800), |_| state)
    }

    fn rect(y: i32, height: i32) -> Rect {
        Rect {
            x: 0,
            y,
            width: 42,
            height,
        }
    }

    #[test]
    fn the_clock_sits_at_the_bottom_as_in_tint2() {
        let (scene, targets) = build(&Config::default(), State::Normal);
        // 1 px border, 1 px padding and lines of 11 and 15 px
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].rect, rect(770, 30));
        assert_eq!(
            targets[0].id,
            ItemId {
                module: 4,
                group: 0,
                part: Part::Entry(0)
            }
        );
        // the empty taskbar fills the rest
        assert_eq!(scene.len(), 4);
        assert!(matches!(&scene[0], Op::Box { rect: r, .. } if *r == rect(0, 768)));
        assert!(matches!(&scene[1], Op::Box { rect: r, .. } if *r == rect(770, 30)));
        let lines: Vec<_> = scene[2..]
            .iter()
            .map(|op| match op {
                Op::Text { rect, baseline, .. } => (rect.x, rect.y, rect.width, *baseline),
                _ => panic!("not text"),
            })
            .collect();
        assert_eq!(lines, [(2, 772, 38, 9), (2, 783, 38, 12)]);
    }

    /// Launcher, taskbar, tray and clock, with `count` tray icons.
    fn build_tray(count: Option<u64>) -> (Scene, Vec<Target>) {
        let icons: Option<Vec<TrayIcon>> = count.map(|n| {
            (1..=n)
                .map(|key| TrayIcon {
                    key,
                    picture: Picture::Named {
                        name: "x".into(),
                        revision: 0,
                    },
                    overlay: None,
                })
                .collect()
        });
        let content = Content {
            clock: &["23 Dec".to_owned(), "18:42".to_owned()],
            clock_metrics: &METRICS,
            tray: icons.as_deref(),
            ..empty()
        };
        layout(&Config::default(), &content, (42, 800), |_| State::Normal)
    }

    /// As measured with tint2: 11 px empty, 36 with one icon, 61 with two.
    #[test]
    fn the_tray_sits_above_the_clock_as_in_tint2() {
        for (count, height) in [(0, 11), (1, 36), (2, 61)] {
            let (scene, targets) = build_tray(Some(count));
            let top = 800 - 30 - 2 - height;
            let boxed = |r: Rect| {
                scene
                    .iter()
                    .any(|op| matches!(op, Op::Box { rect, .. } if *rect == r))
            };
            assert!(boxed(rect(top, height)), "{count}");
            assert!(boxed(rect(0, top - 2)), "the taskbar gives way");
            assert_eq!(targets.len(), count as usize + 1);
            if count == 2 {
                assert_eq!(targets[0].id.part, Part::Tray(1));
                // the whole width of the bar, one spacing apart
                assert_eq!(targets[0].rect, rect(top + 6, 24));
                assert_eq!(targets[1].rect, rect(top + 31, 24));
                let at: Vec<_> = scene
                    .iter()
                    .filter_map(|op| match op {
                        Op::Image { rect, .. } => Some((rect.x, rect.width)),
                        _ => None,
                    })
                    .collect();
                assert_eq!(at, [(9, 24), (9, 24)]);
            }
        }
        // no bus: no box and no gap
        let (scene, targets) = build_tray(None);
        assert_eq!(targets.len(), 1);
        assert!(
            scene
                .iter()
                .any(|op| matches!(op, Op::Box { rect: r, .. } if *r == rect(0, 768)))
        );
    }

    fn build_launcher(config: &Config, icons: usize, hovered: usize) -> (Scene, Vec<Target>) {
        let names: Vec<Face> = (0..icons)
            .map(|i| Face::Icon(i.to_string().into()))
            .collect();
        let content = Content {
            launcher: &names,
            buttons: &[],
            ..empty()
        };
        layout(config, &content, (config.panel.size as i32, 800), |id| {
            if id.part == Part::Entry(hovered) {
                State::Pressed
            } else {
                State::Normal
            }
        })
    }

    fn icons(scene: &Scene) -> Vec<(Rect, [Asb; 2])> {
        scene
            .iter()
            .filter_map(|op| match op {
                Op::Icon { rect, adjust, .. } => Some((*rect, *adjust)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_launcher_is_laid_out_as_in_tint2() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Launcher];
        let (scene, targets) = build_launcher(&config, 3, 1);
        assert!(matches!(&scene[0], Op::Box { rect: r, .. } if *r == rect(0, 86)));
        let square = |y| Rect {
            x: 9,
            y,
            width: 24,
            height: 24,
        };
        let drawn = icons(&scene);
        let rects: Vec<_> = drawn.iter().map(|d| d.0).collect();
        assert_eq!(rects, [square(6), square(31), square(56)]);
        assert_eq!(drawn[0].1, [Asb::IDENTITY; 2]);
        assert_eq!(drawn[1].1, [Asb::IDENTITY, Asb::new(100, 0, 25)]);
        // the whole width of the bar is clickable
        assert_eq!(targets.len(), 3);
        assert_eq!(targets[1].rect, rect(31, 24));
        let hit = target_at(&targets, 0.0, 31.0).map(|id| id.part);
        assert_eq!(hit, Some(Part::Entry(1)));
        assert_eq!(target_at(&targets, 20.0, 30.5), None);
    }

    #[test]
    fn a_wide_bar_takes_several_columns() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Launcher];
        config.panel.size = 64;
        // 52 px inside: two columns of 24 and 3 px to share
        let (scene, targets) = build_launcher(&config, 3, 9);
        let places: Vec<_> = icons(&scene).iter().map(|d| (d.0.x, d.0.y)).collect();
        assert_eq!(places, [(7, 6), (32, 6), (7, 31)]);
        assert_eq!(targets[1].rect.width, 24);
        assert!(matches!(&scene[0], Op::Box { rect, .. } if rect.height == 61));

        // a narrow bar makes the icons smaller
        config.panel.size = 30;
        let (scene, _) = build_launcher(&config, 1, 9);
        assert_eq!(icons(&scene)[0].0.width, 18);
        config.panel.size = 1;
        assert!(build_launcher(&config, 3, 9).0.is_empty());
    }

    #[test]
    fn boxes_of_buttons_look_like_the_launcher() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Buttons(0), Item::Buttons(1), Item::Buttons(7)];
        let glyph = Face::Glyph {
            text: "g".to_owned(),
            font: config.clock.lines[0].font.clone(),
            color: Color::rgb(0x646464, 100),
            metrics: LineMetrics {
                height: 20,
                ascent: 15,
            },
        };
        let boxes = [vec![glyph.clone(), Face::Icon("i".into())], vec![glyph]];
        let content = Content {
            buttons: &boxes,
            ..empty()
        };
        let pressed = ItemId {
            module: 1,
            group: 0,
            part: Part::Entry(0),
        };
        let (scene, targets) = layout(&config, &content, (42, 800), |id| {
            if id == pressed {
                State::Pressed
            } else {
                State::Normal
            }
        });
        let at: Vec<_> = targets
            .iter()
            .map(|t| (t.id.module, t.id.part, t.rect.y))
            .collect();
        // As the launcher: 24 px cells 1 apart, 6 from the box's edge, boxes 2 apart. A box
        // that is not there takes no room.
        assert_eq!(
            at,
            [
                (0, Part::Entry(0), 6),
                (0, Part::Entry(1), 31),
                (1, Part::Entry(0), 69)
            ]
        );
        let colours: Vec<_> = scene
            .iter()
            .filter_map(|op| match op {
                Op::Text { color, rect, .. } => Some((color.r, rect.height)),
                _ => None,
            })
            .collect();
        // Brightened by 25 % while pressed.
        assert_eq!(colours, [(100, 24), (163, 24)]);
    }

    #[test]
    fn an_empty_launcher_takes_no_room() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Launcher, Item::Clock];
        let content = empty();
        let (scene, targets) = layout(&config, &content, (42, 800), |_| State::Normal);
        assert_eq!(scene.len(), 1);
        assert_eq!(targets[0].rect.y, 0);
    }

    #[test]
    fn items_follow_the_configured_order() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Clock, Item::Taskbar, Item::Clock];
        config.panel.padding = [1, 5];
        let (_, targets) = build(&config, State::Normal);
        let rects: Vec<_> = targets.iter().map(|t| (t.id.module, t.rect.y)).collect();
        assert_eq!(rects, [(0, 5), (2, 765)]);
        assert_eq!(targets[0].rect.width, 40);

        config.panel.items = vec![Item::Clock];
        assert_eq!(build(&config, State::Normal).1[0].rect.y, 5);
    }

    #[test]
    fn the_pointer_state_changes_the_scene() {
        let normal = build(&Config::default(), State::Normal).0;
        assert_eq!(normal, build(&Config::default(), State::Normal).0);
        assert_ne!(normal, build(&Config::default(), State::Pressed).0);
        // the default hover paint of "box" equals the normal one: nothing to redraw
        assert_eq!(normal, build(&Config::default(), State::Hover).0);
    }

    #[test]
    fn targets_are_hit_inside_only() {
        let (_, targets) = build(&Config::default(), State::Normal);
        let id = targets[0].id;
        assert_eq!(target_at(&targets, 0.0, 770.0), Some(id));
        assert_eq!(target_at(&targets, 41.9, 799.9), Some(id));
        assert_eq!(target_at(&targets, 20.0, 769.9), None);
        assert_eq!(target_at(&targets, 42.0, 780.0), None);
        assert_eq!(target_at(&targets, -0.5, 780.0), None);
    }

    #[test]
    fn a_tiny_bar_does_not_fail() {
        let content = empty();
        layout(&Config::default(), &content, (1, 1), |_| State::Normal);
    }

    fn tasks(count: usize) -> Vec<Task> {
        (0..count)
            .map(|i| Task {
                window: i as u64 + 1,
                icon: "x".into(),
                place: Default::default(),
                used: 0,
                state: match i {
                    1 => TaskState::Minimized,
                    2 => TaskState::Active,
                    _ => TaskState::Normal,
                },
            })
            .collect()
    }

    /// A taskbar between a box of 61 px above and the clock, as in the rig's comparison.
    fn build_tasks(count: usize, anchor: u64, height: i32) -> (Scene, Vec<Target>) {
        let mut config = Config::default();
        config.panel.items = vec![Item::Taskbar];
        let tasks = tasks(count);
        let content = Content {
            tasks: &tasks,
            tray: None,
            anchor: Some(anchor),
            ..empty()
        };
        layout(&config, &content, (42, height), |_| State::Normal)
    }

    fn parts(targets: &[Target]) -> Vec<Part> {
        targets.iter().map(|t| t.id.part).collect()
    }

    #[test]
    fn tasks_are_laid_out_as_in_tint2() {
        let (scene, targets) = build_tasks(3, 3, 800);
        let drawn = icons(&scene);
        let places: Vec<_> = drawn.iter().map(|d| d.0).collect();
        let square = |y| Rect {
            x: 6,
            y,
            width: 32,
            height: 32,
        };
        assert_eq!(places, [square(2), square(37), square(72)]);
        let adjust: Vec<_> = drawn.iter().map(|d| d.1[0]).collect();
        assert_eq!(
            adjust,
            [Asb::new(90, 0, 0), Asb::new(35, 0, 0), Asb::IDENTITY]
        );
        // cells of 40 x 34 inside the box, 1 px apart, clickable over the whole width
        let cell = |y| Rect {
            x: 1,
            y,
            width: 40,
            height: 34,
        };
        assert!(matches!(&scene[1], Op::Box { rect, .. } if *rect == cell(1)));
        assert_eq!(targets[1].rect, rect(36, 34));
        assert_eq!(target_at(&targets, 0.0, 35.5), None);
    }

    fn task_box(workspace: u64, current: bool, count: usize) -> TaskBox {
        TaskBox {
            workspace,
            current,
            tasks: tasks(count),
            anchor: None,
        }
    }

    #[test]
    fn workspace_boxes_share_the_height_as_in_tint2() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Taskbar, Item::Clock];
        let boxes = [
            task_box(1, true, 0),
            task_box(2, false, 2),
            task_box(3, false, 0),
            task_box(4, false, 20),
        ];
        let content = Content {
            boxes: Some(&boxes),
            clock: &["23 Dec".to_owned(), "18:42".to_owned()],
            clock_metrics: &METRICS,
            ..empty()
        };
        let pressed = ItemId {
            module: 0,
            group: 3,
            part: Part::Box,
        };
        let (scene, targets) = layout(&config, &content, (42, 800), |id| {
            if id == pressed {
                State::Pressed
            } else {
                State::Normal
            }
        });
        // tint2 with four desktops: rows 0..191, 193..384, 386..576, 578..768
        let places = [(0, 191), (193, 191), (386, 190), (578, 190)];
        let of_box = |group| {
            targets
                .iter()
                .find(|t| t.id.group == group && t.id.part == Part::Box)
                .unwrap()
                .rect
        };
        for (n, (y, height)) in places.into_iter().enumerate() {
            assert_eq!(of_box(n as u64 + 1), rect(y, height));
        }
        let paint = |y| {
            scene.iter().find_map(|op| match op {
                Op::Box { rect, paint, .. } if rect.y == y => Some(*paint),
                _ => None,
            })
        };
        let current = config.taskbar.current_background.unwrap().normal;
        let other = config.taskbar.background.unwrap();
        assert_eq!(paint(0), Some(current));
        assert_eq!(paint(193), Some(other.normal));
        assert_eq!(paint(386), Some(other.pressed));
        // tasks are inside their box, and hit before it
        let at = |y| target_at(&targets, 0.0, y).map(|id| (id.group, id.part));
        assert_eq!(at(194.0), Some((2, Part::Window(1))));
        assert_eq!(at(229.0), Some((2, Part::Window(2))));
        assert_eq!(at(300.0), Some((2, Part::Box)));
        assert_eq!(at(1.0), Some((1, Part::Box)));
        assert_eq!(at(192.0), None);
        // each box pages by itself
        assert_eq!(at(578.0 + 1.0), Some((4, Part::Window(1))));
        assert!(
            targets
                .iter()
                .any(|t| t.id.group == 4 && matches!(t.id.part, Part::More(_)))
        );
    }

    #[test]
    fn boxes_that_do_not_fit_do_not_fail() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Taskbar];
        let boxes: Vec<TaskBox> = (1..=64).map(|n| task_box(n, false, 3)).collect();
        for height in [0, 1, 100, 800] {
            let content = Content {
                boxes: Some(&boxes),
                ..empty()
            };
            layout(&config, &content, (42, height), |_| State::Normal);
        }
    }

    #[test]
    fn many_tasks_shrink_like_tint2_and_their_icons_with_them() {
        // 702 px for 29 tasks, as measured with tint2: 7 cells of 24 px, then 23 px
        let cells = Cells::new(29, 0, 702, 1, (18, 34), 0);
        assert_eq!(cells.count, 29);
        assert_eq!(cells.more, None);
        assert_eq!(cells.tasks[..2], [(0, 24), (25, 24)]);
        assert_eq!(cells.tasks[7], (175, 23));
        assert_eq!(cells.tasks[28], (679, 23));
        let (scene, _) = build_tasks(29, 1, 704);
        let size = icons(&scene)[0].0;
        assert_eq!((size.x, size.width, size.height), (11, 22, 22));
    }

    #[test]
    fn too_many_tasks_are_paged_around_the_active_one() {
        // 190 px inside: 10 cells of 18 px, 9 of them for tasks
        let (scene, targets) = build_tasks(20, 1, 192);
        assert_eq!(targets.len(), 10);
        assert_eq!(targets[0].id.part, Part::Window(1));
        assert_eq!(targets[9].id.part, Part::More(10));
        assert!(matches!(scene.last(), Some(Op::Text { text, .. }) if text == "+11"));
        assert!(
            icons(&scene)
                .iter()
                .all(|i| i.0.width == 16 || i.0.width == 17)
        );
        // any task of a page keeps that page
        assert_eq!(
            parts(&build_tasks(20, 10, 192).1),
            parts(&build_tasks(20, 18, 192).1)
        );
        // the last page is short, and leads back to the first
        let last = build_tasks(20, 20, 192).1;
        assert_eq!(
            parts(&last),
            [Part::Window(19), Part::Window(20), Part::More(1)]
        );
        // where only one cell fits, it is the active task; where none does, nothing
        assert_eq!(parts(&build_tasks(20, 7, 22).1), [Part::Window(7)]);
        assert!(build_tasks(20, 7, 2).1.is_empty());
    }

    #[test]
    fn icons_and_tasks_stay_inside_a_bar_of_every_size() {
        for size in 16..=200_u32 {
            for edge in [Edge::Left, Edge::Top] {
                let position = if edge.horizontal() { "top" } else { "left" };
                let file = format!("[panel]\nsize = {size}\nposition = \"{position}\"\n");
                let mut config = Config::parse(&file).unwrap();
                config.panel.items = vec![Item::Launcher, Item::Taskbar, Item::Tray];
                let faces = vec![Face::Icon("a".into()), Face::Icon("b".into())];
                let many = tasks(40);
                let along = size as i32 * 12;
                let content = Content {
                    edge,
                    launcher: &faces,
                    tasks: &many,
                    tray: Some(&[]),
                    anchor: Some(1),
                    ..empty()
                };
                let bounds = if edge.horizontal() {
                    (along, size as i32)
                } else {
                    (size as i32, along)
                };
                let (scene, targets) = layout(&config, &content, bounds, |_| State::Normal);
                for (icon, _) in icons(&scene) {
                    assert!(icon.x >= 0 && icon.y >= 0, "{size} {edge:?} {icon:?}");
                    assert!(icon.x + icon.width <= bounds.0, "{size} {edge:?} {icon:?}");
                    assert!(icon.width > 0 && icon.width == icon.height);
                }
                // One column, as at 42; the tasks shrink, and the rest is paged.
                let entries = targets
                    .iter()
                    .filter(|t| matches!(t.id.part, Part::Entry(_)) && t.id.module == 0);
                let across: Vec<_> = entries
                    .map(|t| {
                        if edge.horizontal() {
                            t.rect.y
                        } else {
                            t.rect.x
                        }
                    })
                    .collect();
                assert_eq!(across, [0, 0], "{size} {edge:?}");
                assert!(
                    targets.iter().any(|t| matches!(t.id.part, Part::More(_))),
                    "{size} {edge:?}"
                );
            }
        }
    }

    #[test]
    fn task_icons_are_centred_across_a_thick_bar() {
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            // Full size, shrunk, and shrunk with a count of the hidden ones.
            for (count, along) in [(3, 800), (12, 300), (30, 192)] {
                let mut config = Config::default();
                config.panel.items = vec![Item::Taskbar];
                config.panel.size = 64;
                let tasks = tasks(count);
                let content = Content {
                    edge,
                    tasks: &tasks,
                    ..empty()
                };
                let bounds = if edge.horizontal() {
                    (along, 64)
                } else {
                    (64, along)
                };
                let (scene, _) = layout(&config, &content, bounds, |_| State::Normal);
                let drawn = icons(&scene);
                assert!(!drawn.is_empty());
                for (icon, _) in drawn {
                    let (start, length) = if edge.horizontal() {
                        (icon.y, icon.height)
                    } else {
                        (icon.x, icon.width)
                    };
                    // Half a pixel is left over for an odd size.
                    assert!(
                        (64 - length - 2 * start).abs() <= 1,
                        "{edge:?} {count} {icon:?}"
                    );
                }
            }
        }
    }

    fn cells(count: usize, current: usize) -> Vec<Cell> {
        (0..count)
            .map(|n| Cell {
                workspace: n as u64 + 1,
                label: (n + 1).to_string(),
                current: n == current,
                occupied: n == 1,
            })
            .collect()
    }

    /// The indicator above the clock on `edge`, `size` thick and `along` long.
    fn build_indicator(
        config: &mut Config,
        edge: Edge,
        (size, along): (i32, i32),
        cells: &[Cell],
        labels: Vec<i32>,
    ) -> (Scene, Vec<Target>) {
        config.panel.size = size as u32;
        config.panel.items = vec![Item::Workspaces, Item::Clock];
        let content = Content {
            edge,
            workspaces: cells,
            advances: Advances {
                labels,
                ..Advances::default()
            },
            ..empty()
        };
        let bounds = if edge.horizontal() {
            (along, size)
        } else {
            (size, along)
        };
        layout(config, &content, bounds, |_| State::Normal)
    }

    /// The targets of the cells, and that of the whole indicator.
    fn cell_targets(targets: &[Target]) -> (Vec<Rect>, Rect) {
        let cells = targets
            .iter()
            .filter(|t| t.id.module == 0 && t.id.part == Part::Box)
            .map(|t| t.rect)
            .collect();
        let all = targets
            .iter()
            .find(|t| t.id.module == 0 && t.id.part == Part::Entry(0))
            .unwrap();
        (cells, all.rect)
    }

    #[test]
    fn the_indicator_has_a_cell_per_workspace_on_every_edge() {
        let mut config = Config::default();
        config.workspaces.mark_occupied = true;
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            let (scene, targets) =
                build_indicator(&mut config, edge, (42, 800), &cells(3, 0), vec![6; 3]);
            let turn = |r| {
                Axis {
                    horizontal: edge.horizontal(),
                }
                .turn(r)
            };
            let (hits, all) = cell_targets(&targets);
            // 4 px of border and padding, then the cells 1 apart, over the whole thickness
            let (first, step) = if edge.horizontal() {
                (24, 25)
            } else {
                (20, 21)
            };
            let want: Vec<_> = (0..3).map(|n| turn(rect(4 + n * step, first))).collect();
            assert_eq!(hits, want, "{edge:?}");
            assert_eq!(all, turn(rect(0, 8 + 3 * step - 1)));
            // the module, three cells and the mark of the second
            let boxes: Vec<Rect> = scene
                .iter()
                .filter_map(|op| match op {
                    Op::Box { rect, .. } => Some(*rect),
                    _ => None,
                })
                .collect();
            let drawn = boxes[1];
            assert_eq!((drawn.width, drawn.height), (24, 20), "{edge:?}");
            // in the middle of the thickness
            let (start, length) = if edge.horizontal() {
                (drawn.y, drawn.height)
            } else {
                (drawn.x, drawn.width)
            };
            assert_eq!(start * 2 + length, 42, "{edge:?}");
            let mark = boxes[3];
            assert_eq!((mark.width, mark.height), (8, 2));
            assert_eq!(mark.y, boxes[2].y + boxes[2].height - 3);
        }
    }

    #[test]
    fn the_indicator_stands_in_columns_and_rows() {
        let mut config = Config::default();
        config.workspaces.columns = 2;
        let (_, targets) =
            build_indicator(&mut config, Edge::Left, (42, 800), &cells(4, 0), vec![6; 4]);
        let (hits, _) = cell_targets(&targets);
        // 34 px for two of 16 and 1 between
        let at = |x, y| Rect {
            x,
            y,
            width: 16,
            height: 20,
        };
        assert_eq!(hits, [at(4, 4), at(21, 4), at(4, 25), at(21, 25)]);
        (config.workspaces.columns, config.workspaces.rows) = (0, 2);
        let (_, targets) =
            build_indicator(&mut config, Edge::Top, (42, 800), &cells(4, 0), vec![6; 4]);
        let (hits, _) = cell_targets(&targets);
        let at: Vec<_> = hits.iter().map(|r| (r.x, r.y, r.height)).collect();
        // two rows of 16 px in the 34 of the thickness
        assert_eq!(at, [(4, 4, 16), (29, 4, 16), (4, 21, 16), (29, 21, 16)]);
    }

    #[test]
    fn many_workspaces_leave_room_for_the_others() {
        let mut config = Config::default();
        for edge in [Edge::Left, Edge::Top] {
            let along = |r: Rect| if edge.horizontal() { r.x } else { r.y };
            let many = cells(64, 40);
            let (_, targets) = build_indicator(&mut config, edge, (42, 800), &many, vec![12; 64]);
            let (hits, all) = cell_targets(&targets);
            let length = if edge.horizontal() {
                all.width
            } else {
                all.height
            };
            assert!(length <= 400, "{length}");
            // the page with the current one
            assert!(targets.iter().any(|t| t.id.group == 41));
            assert!(hits.len() < 64);
            assert!(hits.iter().all(|r| along(*r) < 400));
        }
        // a bar with hardly room beside the clock
        let (_, targets) = build_indicator(&mut config, Edge::Left, (42, 50), &cells(9, 8), vec![]);
        assert!(targets.iter().any(|t| t.id.group == 9));
        // no workspaces take no room, and a tiny bar does not fail
        let (scene, targets) = build_indicator(&mut config, Edge::Left, (42, 800), &[], vec![]);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].rect.y, 0);
        assert_eq!(scene.len(), 1);
        for size in 1..12 {
            build_indicator(&mut config, Edge::Left, (size, 9), &cells(5, 0), vec![6; 5]);
        }
    }

    #[test]
    fn a_label_is_centred_cut_off_or_left_out() {
        let mut config = Config::default();
        let texts = |scene: &Scene| -> Vec<(i32, Align)> {
            scene
                .iter()
                .filter_map(|op| match op {
                    Op::Text { rect, align, .. } => Some((rect.width, *align)),
                    _ => None,
                })
                .collect()
        };
        // Names widen the cells to the widest, as far as the bar allows.
        config.workspaces.label = Label::Name;
        let two = cells(2, 0);
        let (scene, _) = build_indicator(&mut config, Edge::Top, (42, 800), &two, vec![50, 300]);
        assert_eq!(texts(&scene), [(120, Align::Center), (118, Align::Left)]);
        let (scene, _) = build_indicator(&mut config, Edge::Left, (42, 800), &two, vec![10, 60]);
        assert_eq!(texts(&scene), [(34, Align::Center), (32, Align::Left)]);
        // Many workspaces do not make the cells too low for their numbers.
        config.workspaces.label = Label::Number;
        let (_, targets) =
            build_indicator(&mut config, Edge::Left, (42, 800), &cells(64, 0), vec![]);
        assert_eq!(
            cell_targets(&targets).0[0].height,
            METRICS[0].ascent.max(10)
        );
        // cells lower than the text
        config.workspaces.label = Label::Number;
        config.workspaces.cell_size = [24, 8];
        let (scene, _) = build_indicator(&mut config, Edge::Left, (42, 800), &two, vec![6, 6]);
        assert!(texts(&scene).is_empty());
    }

    #[test]
    fn the_battery_takes_room_only_when_there_is_one() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Battery, Item::Clock];
        let lines = ["1".to_owned(), "2".to_owned()];
        let content = Content {
            clock: &lines,
            clock_metrics: &METRICS,
            ..empty()
        };
        let (scene, targets) = layout(&config, &content, (42, 100), |_| State::Normal);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].rect.y, 0, "no gap for no battery");
        let with = Content {
            battery: Some((Mark::Glyph("B".into()), Color::rgb(0x00ff00, 100))),
            ..content
        };
        let (with_scene, targets) = layout(&config, &with, (42, 100), |_| State::Normal);
        // 15 of the glyph, and 1 of padding and of border at each end.
        assert_eq!((targets[0].rect.y, targets[0].rect.height), (0, 19));
        assert_eq!(targets[1].rect.y, 21);
        assert!(with_scene.len() > scene.len());
        assert!(with_scene.iter().any(|op| matches!(
            op,
            Op::Text { text, color, rect, .. }
                if text == "B" && color.g == 255 && (rect.y, rect.height) == (2, 15)
        )));
    }

    #[test]
    fn a_drawn_battery_on_its_side_takes_the_width_of_the_bar() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Battery];
        config.battery.orientation = Orientation::Horizontal;
        let green = Color::rgb(0x00ff00, 100);
        let content = |edge, mark| Content {
            edge,
            battery: Some((mark, green)),
            // A line 15 high: a battery 11 high and 22 wide.
            battery_metrics: METRICS[1],
            advances: Advances {
                battery: 9,
                ..Advances::default()
            },
            ..empty()
        };
        let symbol = Mark::Symbol(Symbol::Battery(40));
        let built = |config: &Config, edge: Edge, mark: &Mark, bounds| {
            let (scene, targets) = layout(config, &content(edge, mark.clone()), bounds, |_| {
                State::Normal
            });
            let op = scene.into_iter().find_map(|op| match op {
                Op::Symbol { rect, symbol, .. } => Some((rect, Some(symbol))),
                Op::Text { rect, .. } => Some((rect, None)),
                _ => None,
            });
            (targets[0].rect, op.expect("a battery"))
        };
        // Lower than the upright one, and as wide as before.
        let (item, (rect, drawn)) = built(&config, Edge::Left, &symbol, (42, 100));
        assert_eq!(drawn, Some(Symbol::Battery(40).lying()));
        assert_eq!((item.height, rect.height), (11 + 4, 11));
        assert!(rect.width >= 22, "{rect:?}");
        // In a narrow bar the width decides the height.
        let (item, (rect, _)) = built(&config, Edge::Left, &symbol, (20, 100));
        assert_eq!(rect.height, rect.width / 2);
        assert_eq!(item.height, rect.height + 4);
        // In a horizontal bar it is as wide as it needs, in the middle of the height.
        let (item, (rect, _)) = built(&config, Edge::Bottom, &symbol, (100, 42));
        assert_eq!((rect.width, rect.height), (22, 11));
        assert_eq!(
            item.width,
            across_text(22, [1, 1], config.battery.background)
        );
        assert!((2 * rect.y + rect.height - 42).abs() <= 1, "{rect:?}");
        // A glyph is as it is.
        let glyph = Mark::Glyph("B".into());
        let (item, (rect, drawn)) = built(&config, Edge::Left, &glyph, (42, 100));
        assert_eq!((item.height, rect.height, drawn), (19, 15, None));
        // Upright the battery is as it was.
        config.battery.orientation = Orientation::Vertical;
        let (item, (rect, drawn)) = built(&config, Edge::Left, &symbol, (42, 100));
        assert_eq!(drawn, Some(Symbol::Battery(40)));
        assert_eq!((item.height, rect.height), (19, 15));
    }

    fn turned(r: Rect) -> Rect {
        Axis { horizontal: true }.turn(r)
    }

    /// The rectangles of boxes, icons and images.
    fn shapes(scene: &Scene) -> Vec<Rect> {
        scene
            .iter()
            .filter_map(|op| match op {
                Op::Box { rect, .. } | Op::Icon { rect, .. } | Op::Image { rect, .. } => {
                    Some(*rect)
                }
                _ => None,
            })
            .collect()
    }

    /// Launcher, workspace boxes and tray: all that has no text.
    fn build_icons(edge: Edge, size: u32, along: i32) -> (Scene, Vec<Target>) {
        let mut config = Config::default();
        config.panel.size = size;
        config.panel.items = vec![Item::Launcher, Item::Taskbar, Item::Tray];
        let faces = vec![Face::Icon("a".into()), Face::Icon("b".into())];
        let icons = [TrayIcon {
            key: 1,
            picture: Picture::Named {
                name: "x".into(),
                revision: 0,
            },
            overlay: None,
        }];
        let boxes = [task_box(1, true, 3), task_box(2, false, 0)];
        let content = Content {
            edge,
            launcher: &faces,
            boxes: Some(&boxes),
            tray: Some(&icons),
            ..empty()
        };
        let bounds = if edge.horizontal() {
            (along, size as i32)
        } else {
            (size as i32, along)
        };
        layout(&config, &content, bounds, |_| State::Normal)
    }

    #[test]
    fn every_edge_has_the_same_arrangement_along_and_across() {
        for size in [30, 42, 64] {
            let left = build_icons(Edge::Left, size, 800);
            assert_eq!(left, build_icons(Edge::Right, size, 800));
            let top = build_icons(Edge::Top, size, 800);
            assert_eq!(top, build_icons(Edge::Bottom, size, 800));
            let want: Vec<_> = shapes(&left.0).into_iter().map(turned).collect();
            assert_eq!(shapes(&top.0), want, "{size}");
            let want: Vec<_> = left.1.iter().map(|t| (t.id, turned(t.rect))).collect();
            let got: Vec<_> = top.1.iter().map(|t| (t.id, t.rect)).collect();
            assert_eq!(got, want, "{size}");
        }
    }

    #[test]
    fn a_horizontal_bar_is_hit_up_to_the_screen_edge() {
        let (_, targets) = build_icons(Edge::Bottom, 42, 800);
        let at = |x, y| target_at(&targets, x, y).map(|id| (id.module, id.part));
        // The launcher's two icons side by side, over the whole thickness.
        for y in [0.0, 41.9] {
            assert_eq!(at(6.0, y), Some((0, Part::Entry(0))));
            assert_eq!(at(31.0, y), Some((0, Part::Entry(1))));
            assert_eq!(at(799.0 - 6.0, y), Some((2, Part::Tray(1))));
        }
        // The boxes of the workspaces follow each other from left to right.
        let boxes: Vec<_> = targets
            .iter()
            .filter(|t| t.id.part == Part::Box)
            .map(|t| (t.id.group, t.rect.y, t.rect.height, t.rect.x))
            .collect();
        assert_eq!(boxes.len(), 2);
        assert_eq!((boxes[0].1, boxes[0].2), (0, 42));
        assert!(boxes[1].3 > boxes[0].3);
        assert_eq!(
            at(f64::from(boxes[0].3) + 1.0, 0.0),
            Some((1, Part::Window(1)))
        );
    }

    #[test]
    fn a_thick_horizontal_bar_takes_several_rows() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Launcher];
        config.panel.size = 64;
        let faces = vec![Face::Icon("a".into()); 3];
        let content = Content {
            edge: Edge::Top,
            launcher: &faces,
            ..empty()
        };
        let (scene, targets) = layout(&config, &content, (800, 64), |_| State::Normal);
        let places: Vec<_> = icons(&scene).iter().map(|d| (d.0.x, d.0.y)).collect();
        assert_eq!(places, [(6, 7), (6, 32), (31, 7)]);
        assert_eq!(targets[1].rect.height, 24);
    }

    fn build_texts(edge: Edge, percentage: bool) -> (Scene, Vec<Target>) {
        let mut config = Config::default();
        config.panel.items = vec![Item::Battery, Item::Volume, Item::Clock];
        let face = VolumeFace {
            mark: Mark::Glyph("V".into()),
            color: Color::rgb(0x00ff00, 100),
            percentage: percentage.then(|| "45%".into()),
        };
        let lines = ["23 Dec 18:42".to_owned()];
        let content = Content {
            edge,
            advances: Advances {
                clock: 70,
                battery: 9,
                volume: [12, 28],
                digit: 6,
                ..Advances::default()
            },
            clock: &lines,
            clock_metrics: &METRICS[..1],
            battery: Some((Mark::Glyph("B".into()), Color::rgb(0x00ff00, 100))),
            battery_metrics: METRICS[1],
            volume: Some(&face),
            volume_metrics: [METRICS[1], METRICS[0]],
            ..empty()
        };
        layout(&config, &content, (300, 42), |_| State::Normal)
    }

    #[test]
    fn the_keyboard_layout_is_one_line_on_every_edge() {
        let mut config = Config::default();
        config.panel.items = vec![Item::KeyboardLayout, Item::Clock];
        let lines = ["12:00".to_owned()];
        for (edge, size) in [
            (Edge::Left, (42, 300)),
            (Edge::Right, (42, 300)),
            (Edge::Top, (300, 42)),
            (Edge::Bottom, (300, 42)),
        ] {
            let mut content = Content {
                edge,
                advances: Advances {
                    keyboard_layout: 14,
                    clock: 30,
                    ..Advances::default()
                },
                clock: &lines,
                clock_metrics: &METRICS[..1],
                keyboard_layout: Some("EU"),
                keyboard_layout_metrics: METRICS[0],
                ..empty()
            };
            let (scene, targets) = layout(&config, &content, size, |_| State::Normal);
            assert_eq!(targets.len(), 2, "{edge:?}");
            let item = targets[0].rect;
            let along = if edge.horizontal() {
                // the text, with border, padding and margin at each end
                14 + 2 * (1 + 1 + TEXT_MARGIN)
            } else {
                // a line, with border and padding
                METRICS[0].height + 2 * (1 + 3)
            };
            let got = if edge.horizontal() {
                item.width
            } else {
                item.height
            };
            assert_eq!(got, along, "{edge:?}");
            let text = scene.iter().any(|op| match op {
                Op::Text { text, rect, .. } => {
                    text == "EU" && rect.width >= 14 && rect.height == METRICS[0].height
                }
                _ => false,
            });
            assert!(text, "{edge:?}");
            // Without a name there is no item, and the clock takes its place.
            content.keyboard_layout = None;
            let (_, without) = layout(&config, &content, size, |_| State::Normal);
            assert_eq!(without.len(), 1, "{edge:?}");
            assert_eq!((without[0].rect.x, without[0].rect.y), (item.x, item.y));
        }
    }

    #[test]
    fn text_is_as_wide_as_it_is_in_a_horizontal_bar() {
        let (scene, targets) = build_texts(Edge::Top, true);
        let rects: Vec<_> = targets.iter().map(|t| t.rect).collect();
        let item = |x, width| Rect {
            x,
            y: 0,
            width,
            height: 42,
        };
        // Border, padding and margin are 6 at each end. The battery's glyph has a square slot of
        // its line's 15, as has the volume's, whose number stands beside it.
        assert_eq!(rects, [item(0, 27), item(29, 55), item(86, 82)]);
        let texts: Vec<_> = scene
            .iter()
            .filter_map(|op| match op {
                Op::Text { text, rect, .. } => {
                    Some((text.as_str(), rect.x, rect.y, rect.width, rect.height))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            texts,
            [
                ("B", 6, 13, 15, 15),
                ("V", 35, 13, 15, 15),
                ("45%", 50, 15, 28, 11),
                ("23 Dec 18:42", 92, 15, 70, 11),
            ]
        );
        assert_eq!(build_texts(Edge::Bottom, true), (scene, targets));
        let (_, without) = build_texts(Edge::Top, false);
        assert_eq!(without[1].rect.width, 27);
    }

    /// The count of hidden tasks is wider than the smallest cell of a task.
    #[test]
    fn the_count_of_hidden_tasks_has_room_in_a_horizontal_bar() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Taskbar];
        let tasks = tasks(120);
        let content = Content {
            edge: Edge::Bottom,
            advances: Advances {
                digit: 7,
                ..Advances::default()
            },
            tasks: &tasks,
            anchor: Some(1),
            ..empty()
        };
        let (scene, targets) = layout(&config, &content, (192, 42), |_| State::Normal);
        let more = targets.last().unwrap();
        assert!(matches!(more.id.part, Part::More(_)));
        // three digits, the sign and a pixel at each side
        assert_eq!((more.rect.width, more.rect.x + more.rect.width), (30, 191));
        assert!(matches!(scene.last(), Some(Op::Text { rect, .. }) if rect.width == 30));
        assert!(
            targets[..targets.len() - 1]
                .iter()
                .all(|t| t.rect.width >= 18)
        );
        // Where not even a task fits beside it, only the active one is shown.
        let (_, narrow) = layout(&config, &content, (40, 42), |_| State::Normal);
        assert!(narrow.len() <= 2, "{narrow:?}");
    }

    #[test]
    fn the_sign_moves_in_from_a_round_corner_of_the_bar() {
        let at =
            |background: Option<Background>, size| sign(Color::default(), size, background).1.rect;
        let round = |radius| {
            Some(Background {
                radius,
                border_width: 1,
                ..Background::default()
            })
        };
        let corner = |x, side| Rect {
            x,
            y: x,
            width: side,
            height: side,
        };
        assert_eq!(at(None, (42, 800)), corner(0, 14));
        assert_eq!(at(round(0), (42, 800)), corner(0, 14));
        assert_eq!(at(round(8), (42, 800)), corner(4, 14));
        // no rounder than the bar is thick
        assert_eq!(at(round(100), (800, 20)), corner(4, 14));
        assert_eq!(at(round(30), (42, 800)), corner(7, 14));
    }

    /// A bar whose items are those of a file.
    fn grouped(file: &str) -> Config {
        Config::parse(file).unwrap()
    }

    /// A clock of two lines and a battery, as a vertical bar measures them.
    fn group_content<'a>(clock: &'a [String]) -> Content<'a> {
        Content {
            clock,
            clock_metrics: &METRICS,
            battery: Some((Mark::Glyph("b".to_owned()), Color::default())),
            battery_metrics: METRICS[1],
            ..empty()
        }
    }

    fn lines() -> Vec<String> {
        vec!["23 Dec".to_owned(), "18:42".to_owned()]
    }

    fn boxes(scene: &Scene) -> Vec<Rect> {
        scene
            .iter()
            .filter_map(|op| match op {
                Op::Box { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect()
    }

    const TWO: &str = "[panel]\nitems = [\"group:a\"]\n\
                       [group.a]\nitems = [\"clock\", \"battery\"]\n\
                       [clock]\nbackground = \"box\"\n";

    #[test]
    fn a_group_is_one_box_with_its_members_along_it() {
        let config = grouped(TWO);
        let clock = lines();
        let content = group_content(&clock);
        let (scene, targets) = layout(&config, &content, (42, 800), |_| State::Normal);
        // the group's border and padding, the clock's lines and padding, the spacing and the
        // battery's glyph and padding; no box of a member, whatever its table says
        assert_eq!(boxes(&scene), [rect(0, 2 * 2 + 28 + 2 + 17)]);
        let found: Vec<_> = targets.iter().map(|t| (t.id.module, t.rect)).collect();
        assert_eq!(found, [(0, rect(2, 28)), (1, rect(32, 17))]);
        // what is between and around them is of none
        for y in [0.0, 1.0, 30.0, 31.0, 49.0, 50.0] {
            assert_eq!(target_at(&targets, 20.0, y), None, "{y}");
        }
        assert_eq!(target_at(&targets, 0.0, 2.0).map(|i| i.module), Some(0));
        assert_eq!(target_at(&targets, 41.0, 48.0).map(|i| i.module), Some(1));
        // only what the pointer is on is marked, inside the group's box
        let over = |id: ItemId| {
            if id.module == 1 {
                State::Hover
            } else {
                State::Normal
            }
        };
        let (scene, _) = layout(&config, &content, (42, 800), over);
        let mark = Rect {
            x: 2,
            y: 32,
            width: 38,
            height: 17,
        };
        assert_eq!(boxes(&scene)[1..], [mark]);
    }

    #[test]
    fn a_group_on_a_horizontal_bar_runs_along_it() {
        let config = grouped(TWO);
        let clock = lines();
        let content = Content {
            edge: Edge::Top,
            advances: Advances {
                clock: 40,
                battery: 10,
                ..Advances::default()
            },
            ..group_content(&clock[..1])
        };
        let (scene, targets) = layout(&config, &content, (800, 42), |_| State::Normal);
        // the clock: 40 of text, padding 1 and the margin 4 at each end; the battery's slot is
        // as wide as its line is high
        let (clock, battery) = (50, 25);
        let width = 2 * 2 + clock + 2 + battery;
        assert_eq!(
            boxes(&scene),
            [Rect {
                x: 0,
                y: 0,
                width,
                height: 42
            }]
        );
        let found: Vec<_> = targets
            .iter()
            .map(|t| (t.rect.x, t.rect.width, t.rect.y, t.rect.height))
            .collect();
        assert_eq!(found, [(2, clock, 0, 42), (4 + clock, battery, 0, 42)]);
    }

    #[test]
    fn an_empty_member_takes_nothing_and_an_empty_group_is_not_drawn() {
        let file = "[panel]\nitems = [\"group:a\", \"clock\"]\n\
                    [group.a]\nitems = [\"tray\", \"volume\", \"battery\"]\n";
        let config = grouped(file);
        let clock = lines();
        let none: [TrayIcon; 0] = [];
        // a tray without icons, which alone would keep its box, and no sound server
        let content = Content {
            tray: Some(&none),
            ..group_content(&clock)
        };
        let (scene, targets) = layout(&config, &content, (42, 800), |_| State::Normal);
        assert_eq!(boxes(&scene)[0], rect(0, 4 + 17));
        // the members keep their places in the list: the battery is the third
        let modules: Vec<_> = targets.iter().map(|t| t.id.module).collect();
        assert_eq!(modules, [2, 3]);
        assert_eq!(targets[1].rect.y, 4 + 17 + 2);
        // nothing left: no box, no spacing
        let content = Content {
            tray: Some(&none),
            battery: None,
            ..group_content(&clock)
        };
        let (scene, targets) = layout(&config, &content, (42, 800), |_| State::Normal);
        assert_eq!(boxes(&scene).len(), 1);
        assert_eq!(targets.len(), 1);
        assert_eq!((targets[0].id.module, targets[0].rect.y), (3, 0));
    }

    #[test]
    fn an_indicator_in_a_group_gives_way() {
        let file = "[panel]\nitems = [\"group:a\", \"clock\"]\n\
                    [group.a]\nitems = [\"workspaces\", \"battery\"]\npadding = [3, 5]\n";
        let config = grouped(file);
        let cells = cells(20, 0);
        let clock = lines();
        let content = Content {
            workspaces: &cells,
            ..group_content(&clock)
        };
        let (_, targets) = layout(&config, &content, (42, 800), |_| State::Normal);
        let end = |t: &[Target]| t.iter().map(|t| t.rect.y + t.rect.height).max().unwrap();
        let free = end(&targets);
        // where the others leave too little, all of it still ends within the bar
        let (_, targets) = layout(&config, &content, (42, 200), |_| State::Normal);
        assert!(free > 200, "{free}");
        assert!((150..=200).contains(&end(&targets)), "{targets:?}");
        let last = targets.last().unwrap();
        assert_eq!(last.id.module, 2);
    }

    #[test]
    fn hostile_groups_do_not_fail() {
        let many = "\"clock\", \"battery\", \"tray\", \"workspaces\", ".repeat(500);
        let file = format!(
            "[panel]\nitems = [\"group:a\", \"taskbar\", \"group:a\"]\n\
             [group.a]\nitems = [{many}]\npadding = [1000, 1000]\nspacing = 1000\n"
        );
        let config = grouped(&file);
        let clock = lines();
        let cells = cells(100, 7);
        let content = Content {
            workspaces: &cells,
            tray: Some(&[]),
            ..group_content(&clock)
        };
        for size in [(1, 1), (42, 800), (1000, 20)] {
            let (_, targets) = layout(&config, &content, size, |_| State::Hover);
            for t in targets {
                t.rect.contains(1.0, 1.0);
            }
        }
    }

    #[test]
    fn the_mark_is_rounded_as_the_group_is() {
        let file = format!("{TWO}[background.box]\nfill = \"#000000\"\nradius = 10\n");
        let config = grouped(&file);
        let clock = lines();
        let content = group_content(&clock);
        let (scene, _) = layout(&config, &content, (42, 800), |_| State::Pressed);
        let radii: Vec<_> = scene
            .iter()
            .filter_map(|op| match op {
                Op::Box { radius, .. } => Some(*radius),
                _ => None,
            })
            .collect();
        // the group's, and two marks 2 px inside it
        assert_eq!(radii, [10, 8, 8]);
    }
}
