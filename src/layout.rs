//! Places the panel items along the bar, from top to bottom, and asks each to draw itself.
//! Every item registers what can be clicked, so that modules share hover and click handling.

use std::rc::Rc;

use crate::asb::Asb;
use crate::config::{Config, Font, Item};
use crate::placement::TaskBox;
use crate::scene::{Align, Op, Picture, Rect, Scene};
use crate::style::{Background, Color, State};
use crate::symbols::Symbol;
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

/// What the volume module shows.
#[derive(Clone, Debug, PartialEq)]
pub struct VolumeFace {
    pub mark: Mark,
    pub color: Color,
    /// The number under the glyph, if it is shown.
    pub percentage: Option<String>,
}

/// What the modules show and how their text measures.
pub struct Content<'a> {
    /// The launcher's cells, in order.
    pub launcher: &'a [Face],
    /// The cells of each box of buttons.
    pub buttons: &'a [Vec<Face>],
    /// The clock's lines, formatted.
    pub clock: &'a [String],
    pub clock_metrics: &'a [LineMetrics],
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
    push_box(&mut scene, panel.background, bounds, State::Normal);
    let border = border_of(panel.background);
    let [x, y] = panel.padding.map(|p| p as i32);
    let area = bounds.inset(border + x, border + y);

    let launcher = Grid::launcher(config, content.launcher.len(), area.width);
    let tray = Grid::tray(config, content.tray.map(<[_]>::len), area.width);
    // `None` fills what the others leave.
    let lengths: Vec<Option<i32>> = panel
        .items
        .iter()
        .map(|item| match item {
            Item::Taskbar => None,
            Item::Clock => Some(clock_length(config, content)),
            Item::Launcher => Some(launcher.length),
            Item::Tray => Some(tray.length),
            Item::Battery => Some(battery_length(config, content)),
            Item::Volume => Some(volume_length(config, content)),
            Item::Buttons(n) => {
                Some(Grid::launcher(config, faces(content, *n).len(), area.width).length)
            }
        })
        .collect();
    // An item that shows nothing takes no spacing either.
    let shown = lengths.iter().filter(|l| **l != Some(0)).count() as i32;
    let gaps = panel.spacing as i32 * (shown - 1).max(0);
    let fixed: i32 = lengths.iter().flatten().sum();
    let fillers = lengths.iter().filter(|l| l.is_none()).count() as i32;
    let mut free = (area.height - fixed - gaps).max(0);
    let mut fillers_left = fillers;

    let mut top = area.y;
    for (module, (item, length)) in panel.items.iter().zip(lengths).enumerate() {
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
        let id = |part| ItemId {
            module,
            group: 0,
            part,
        };
        match item {
            Item::Taskbar => {
                // The whole width of the bar, as in tint2.
                let wide = |hit: Rect| Rect {
                    x: bounds.x,
                    width: bounds.width,
                    ..hit
                };
                let Some(boxes) = content.boxes else {
                    push_box(&mut scene, config.taskbar.background, rect, State::Normal);
                    let hits = draw_tasks(
                        &mut scene,
                        config,
                        (content.tasks, content.anchor),
                        content.more_metrics,
                        rect,
                        |part| state(id(part)),
                    );
                    targets.extend(hits.into_iter().map(|(part, hit)| Target {
                        id: id(part),
                        rect: wide(hit),
                    }));
                    continue_below(&mut top, length, panel.spacing);
                    continue;
                };
                for (task_box, rect) in boxes.iter().zip(shares(rect, boxes.len(), panel.spacing)) {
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
                    push_box(&mut scene, background, rect, state(id(Part::Box)));
                    let hits = draw_tasks(
                        &mut scene,
                        config,
                        (&task_box.tasks, task_box.anchor),
                        content.more_metrics,
                        rect,
                        |part| state(id(part)),
                    );
                    // The tasks first: the box is what is left.
                    targets.extend(hits.into_iter().chain([(Part::Box, rect)]).map(
                        |(part, hit)| Target {
                            id: id(part),
                            rect: wide(hit),
                        },
                    ));
                }
            }
            Item::Launcher | Item::Buttons(_) => {
                let (cells, grid) = match item {
                    Item::Buttons(n) => {
                        let cells = faces(content, *n);
                        (cells, Grid::launcher(config, cells.len(), area.width))
                    }
                    _ => {
                        let cells = content.launcher;
                        (cells, Grid::launcher(config, cells.len(), area.width))
                    }
                };
                draw_cells(&mut scene, config, cells, &grid, rect, |index| {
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
                        rect: hit,
                    }
                }));
            }
            Item::Tray => {
                let Some(icons) = content.tray else {
                    continue;
                };
                push_box(&mut scene, config.tray.background, rect, State::Normal);
                for (index, icon) in icons.iter().enumerate() {
                    let cell = tray.cell(index, rect);
                    let id = id(Part::Tray(icon.key));
                    draw_tray_icon(&mut scene, config, icon, cell, state(id));
                    let mut hit = cell;
                    if tray.columns == 1 {
                        (hit.x, hit.width) = (bounds.x, bounds.width);
                    }
                    targets.push(Target { id, rect: hit });
                }
            }
            Item::Battery => {
                if length > 0 {
                    let id = id(Part::Entry(0));
                    draw_battery(&mut scene, config, content, rect, state(id));
                    targets.push(Target { id, rect });
                }
            }
            Item::Volume => {
                if length > 0 {
                    let id = id(Part::Entry(0));
                    draw_volume(&mut scene, config, content, rect, state(id));
                    targets.push(Target { id, rect });
                }
            }
            Item::Clock => {
                let id = id(Part::Entry(0));
                draw_clock(&mut scene, config, content, rect, state(id));
                targets.push(Target { id, rect });
            }
        }
        continue_below(&mut top, length, panel.spacing);
    }
    (scene, targets)
}

/// Moves `top` past an item of `length`; an empty one takes no spacing.
fn continue_below(top: &mut i32, length: i32, spacing: u32) {
    if length > 0 {
        *top += length + spacing as i32;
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
        });
    }
}

/// Icons in rows, as tint2 arranges them on a vertical panel.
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
    fn launcher(config: &Config, count: usize, width: i32) -> Self {
        let launcher = &config.launcher;
        let grid = Self::new(
            count,
            width,
            launcher.icon_size,
            border_of(launcher.background),
            launcher.padding,
            launcher.spacing,
        );
        if count == 0 || grid.size == 0 {
            return Self { length: 0, ..grid };
        }
        grid
    }

    /// An empty tray keeps its box, as tint2's does; without a bus there is none.
    fn tray(config: &Config, count: Option<usize>, width: i32) -> Self {
        let tray = &config.tray;
        let grid = Self::new(
            count.unwrap_or(0),
            width,
            tray.icon_size,
            border_of(tray.background),
            tray.padding,
            tray.spacing,
        );
        if count.is_none() {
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

/// The cells of the box of buttons `n`.
fn faces<'a>(content: &Content<'a>, n: usize) -> &'a [Face] {
    content.buttons.get(n).map_or(&[], Vec::as_slice)
}

/// The launcher and the boxes of buttons look alike.
fn draw_cells(
    scene: &mut Scene,
    config: &Config,
    faces: &[Face],
    grid: &Grid,
    rect: Rect,
    state: impl Fn(usize) -> State,
) {
    if grid.length == 0 {
        return;
    }
    push_box(scene, config.launcher.background, rect, State::Normal);
    for (index, face) in faces.iter().enumerate() {
        let cell = grid.cell(index, rect);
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
    /// Top and height of each, then of the cell for the rest.
    tasks: Vec<(i32, i32)>,
    more: Option<(i32, i32)>,
}

impl Cells {
    /// tint2's arrangement while the cells are at least `min` high: all of `max`, or else the
    /// space shared evenly, the first cells taking what is left over. Then pages of `min`, the
    /// one with the task at `anchor`, and a last cell for the rest.
    fn new(count: usize, anchor: usize, free: i32, spacing: i32, min: i32, max: i32) -> Self {
        let n = i32::try_from(count).unwrap_or(i32::MAX);
        let max = max.max(1);
        let min = min.clamp(1, max);
        let fits = (free.max(0).saturating_add(spacing)) / (min + spacing);
        // Cells that share the space, and how many of them hold tasks.
        let (cells, page) = if n <= fits {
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
        let room = free - (cells - 1) * spacing;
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
        let more = (count > shown && places.len() > page).then(|| places[page]);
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
    (tasks, anchor): (&[Task], Option<u64>),
    more_metrics: LineMetrics,
    rect: Rect,
    state: impl Fn(Part) -> State,
) -> Vec<(Part, Rect)> {
    let taskbar = &config.taskbar;
    let border = border_of(taskbar.background);
    let [x, y] = taskbar.padding.map(|p| p as i32);
    let inner = rect.inset(border + x, border + y);
    let anchor = tasks
        .iter()
        .position(|t| Some(t.window) == anchor)
        .unwrap_or(0);
    let cells = Cells::new(
        tasks.len(),
        anchor,
        inner.height,
        taskbar.spacing as i32,
        taskbar.task_min_size as i32,
        taskbar.task_size as i32,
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
        push_box(scene, background, cell, state);
        let size = (full.min(cell.height - 2 * edge)).max(0);
        if size > 0 {
            // At tint2's place when full size; a smaller one keeps the same centre.
            let left = edge + taskbar.task_padding as i32 + (full - size) / 2;
            let left = left.min(cell.width - edge - size).max(0);
            scene.push(Op::Icon {
                rect: Rect {
                    x: cell.x + left,
                    y: cell.y + (cell.height - size) / 2,
                    width: size,
                    height: size,
                },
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
        push_box(scene, taskbar.task_background, cell, state(part));
        if let Some(line) = config.clock.lines.first() {
            let metrics = more_metrics;
            scene.push(Op::Text {
                rect: cell,
                text: format!("+{}", tasks.len() - cells.count),
                font: line.font.clone(),
                color: config.clock.color,
                align: Align::Center,
                baseline: (cell.height - metrics.height) / 2 + metrics.ascent,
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

fn battery_length(config: &Config, content: &Content<'_>) -> i32 {
    let battery = &config.battery;
    if content.battery.is_none() {
        return 0;
    }
    content.battery_metrics.height + 2 * (battery.padding[1] as i32 + border_of(battery.background))
}

fn draw_battery(
    scene: &mut Scene,
    config: &Config,
    content: &Content<'_>,
    rect: Rect,
    state: State,
) {
    let battery = &config.battery;
    let Some((mark, color)) = &content.battery else {
        return;
    };
    push_box(scene, battery.background, rect, state);
    let border = border_of(battery.background);
    let [x, y] = battery.padding.map(|p| p as i32);
    let inner = rect.inset(border + x, border + y);
    scene.push(mark_op(
        mark,
        inner,
        &battery.font,
        *color,
        content.battery_metrics,
    ));
}

fn volume_length(config: &Config, content: &Content<'_>) -> i32 {
    let volume = &config.volume;
    let Some(face) = content.volume else {
        return 0;
    };
    let [glyph, percentage] = content.volume_metrics;
    let text = face.percentage.as_ref().map_or(0, |_| percentage.height);
    glyph.height + text + 2 * (volume.padding[1] as i32 + border_of(volume.background))
}

fn draw_volume(
    scene: &mut Scene,
    config: &Config,
    content: &Content<'_>,
    rect: Rect,
    state: State,
) {
    let volume = &config.volume;
    let Some(face) = content.volume else {
        return;
    };
    push_box(scene, volume.background, rect, state);
    let border = border_of(volume.background);
    let [x, y] = volume.padding.map(|p| p as i32);
    let inner = rect.inset(border + x, border + y);
    let [glyph, percentage] = content.volume_metrics;
    let top = Rect {
        height: glyph.height,
        ..inner
    };
    scene.push(mark_op(&face.mark, top, &volume.font, face.color, glyph));
    if let Some(text) = &face.percentage {
        scene.push(Op::Text {
            rect: Rect {
                y: inner.y + glyph.height,
                height: percentage.height,
                ..inner
            },
            text: text.clone(),
            font: volume.percentage_font.clone(),
            color: face.color,
            align: Align::Center,
            baseline: percentage.ascent,
        });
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

fn clock_length(config: &Config, content: &Content<'_>) -> i32 {
    let clock = &config.clock;
    let text: i32 = content.clock_metrics.iter().map(|m| m.height).sum();
    let gaps = clock.spacing as i32 * (content.clock_metrics.len() as i32 - 1).max(0);
    text + gaps + 2 * (clock.padding[1] as i32 + border_of(clock.background))
}

fn draw_clock(scene: &mut Scene, config: &Config, content: &Content<'_>, rect: Rect, state: State) {
    let clock = &config.clock;
    push_box(scene, clock.background, rect, state);
    let border = border_of(clock.background);
    let [x, y] = clock.padding.map(|p| p as i32);
    let inner = rect.inset(border + x, border + y);
    let mut top = inner.y;
    for ((text, line), metrics) in content
        .clock
        .iter()
        .zip(&clock.lines)
        .zip(content.clock_metrics)
    {
        scene.push(Op::Text {
            rect: Rect {
                y: top,
                height: metrics.height,
                ..inner
            },
            text: text.clone(),
            font: line.font.clone(),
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
            launcher: &[],
            buttons: &[],
            clock: &[],
            clock_metrics: &[],
            tasks: &[],
            boxes: None,
            tray: None,
            battery: None,
            battery_metrics: METRICS[1],
            volume: None,
            volume_metrics: Default::default(),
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
        layout(config, &content, (config.panel.width as i32, 800), |id| {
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
        config.panel.width = 64;
        // 52 px inside: two columns of 24 and 3 px to share
        let (scene, targets) = build_launcher(&config, 3, 9);
        let places: Vec<_> = icons(&scene).iter().map(|d| (d.0.x, d.0.y)).collect();
        assert_eq!(places, [(7, 6), (32, 6), (7, 31)]);
        assert_eq!(targets[1].rect.width, 24);
        assert!(matches!(&scene[0], Op::Box { rect, .. } if rect.height == 61));

        // a narrow bar makes the icons smaller
        config.panel.width = 30;
        let (scene, _) = build_launcher(&config, 1, 9);
        assert_eq!(icons(&scene)[0].0.width, 18);
        config.panel.width = 1;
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
        let cells = Cells::new(29, 0, 702, 1, 18, 34);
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
}
