//! What the calendar looks like, apart from Wayland: its size, which does not change with the
//! month, how several months fit into the room there is, the scene and what can be clicked.

use jiff::civil::{Date, Weekday};

use super::{Month, Months, ROWS, grid, row_week};
use crate::config::{self, Font, Weekdays};
use crate::locale::Names;
use crate::paint::UNSCALED;
use crate::scene::{Align, Op, Rect, Scene};
use crate::style::{Background, Color, Paint, State};
use crate::text::{LineMetrics, Text, pixels};

/// Around a number or a name in its cell.
const CELL_PADDING: (i32, i32) = (8, 4);
/// Between the title and the table, and between the table and the clocks.
const GAP: i32 = 4;
/// Between the label of a further clock and its time, and from the table's edges.
const CLOCK_GAP: i32 = 12;
const CLOCK_INSET: i32 = 4;
/// Between the months of a view of several, at least.
const BLOCK_GAP: i32 = 8;
/// How much smaller the text of several months may get, one step after the other, and the
/// smallest font in points that it gets to.
const SMALLER: [f32; 4] = [0.85, 0.75, 0.65, 0.55];
const SMALLEST: f32 = 6.0;
/// Of the cells and the grid's line together, so that all lines are equally wide at the usual
/// fractional scales.
const PITCH_STEP: i32 = 4;

/// What can be clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Previous,
    Next,
    /// Back to today's month.
    Title,
    Day(Date),
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub scene: Scene,
    pub hits: Vec<(Rect, Hit)>,
}

impl View {
    pub fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        let found = self.hits.iter().find(|(rect, _)| rect.contains(x, y));
        found.map(|(_, hit)| *hit)
    }
}

/// What a calendar shows at one time.
pub struct Page<'a> {
    pub month: Month,
    pub today: Date,
    pub hover: Option<Hit>,
    /// The day just copied, and what was copied.
    pub copied: Option<(Date, &'a str)>,
    /// Label and time of each further clock.
    pub clocks: &'a [(&'a str, String)],
}

/// Where things are, which stays as it is while the calendar is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    pub size: (i32, i32),
    pub months: Months,
    /// Months side by side.
    pub across: i32,
    /// Whether there is a column of week numbers.
    pub weeks: bool,
    /// How the weekdays are written, shorter than configured if that was needed to fit.
    pub weekdays: Weekdays,
    pub first: Weekday,
    /// From the edge to the content.
    edge: i32,
    /// Of the grid's lines; 0 without.
    line: i32,
    /// Width of the table with its lines.
    width: i32,
    /// From one column to the next.
    column: i32,
    columns: i32,
    header: i32,
    /// Top of the table.
    top: i32,
    /// Of the weekday row, 0 without one, and of a row of days.
    weekday_row: i32,
    row: i32,
    clock_row: i32,
    /// Of the name over each month of several, 0 for one.
    caption: i32,
    /// From one month to the next, across and down.
    pitch: (i32, i32),
    /// Width of all months, which the header spans.
    total: i32,
    /// The further clocks' left edge and width, and the top of the first.
    clocks: (i32, i32, i32),
    /// The fonts, smaller than configured if that was needed to fit.
    fonts: [Font; 3],
    font: LineMetrics,
    header_font: LineMetrics,
    weekday_font: LineMetrics,
}

fn up(value: i32, step: i32) -> i32 {
    (value + step - 1) / step * step
}

/// The width of `text` in logical pixels, rounded up.
fn width(fonts: &mut Text, text: &str, font: &Font, scale: u32) -> i32 {
    let size = pixels(font.size) * scale as f32 / UNSCALED as f32;
    let physical = i64::from(fonts.glyphs(text, font, size, |_| {}));
    let scale = i64::from(scale.max(1));
    ((physical * i64::from(UNSCALED) + scale - 1) / scale).min(4096) as i32
}

fn weekday_name(style: Weekdays, names: &Names, day: Weekday) -> String {
    let n = day.to_sunday_zero_offset() as usize;
    match style {
        Weekdays::Short => names.day_abbr[n].to_owned(),
        Weekdays::Single => names.day_abbr[n].chars().take(1).collect(),
        Weekdays::Long => names.days[n].to_owned(),
        Weekdays::None => String::new(),
    }
}

fn title(names: &Names, month: Month) -> String {
    format!("{} {}", names.titles[month.month as usize - 1], month.year)
}

/// How several months are arranged and how small they are.
#[derive(Clone, Copy)]
struct Plan {
    months: Months,
    across: i32,
    weeks: bool,
    weekdays: Weekdays,
    smaller: f32,
}

/// What stays the same whatever the plan.
struct Measures<'a> {
    config: &'a config::Calendar,
    names: &'a Names,
    /// Each further clock's label and texts that are as wide as its time can get.
    clocks: &'a [(&'a str, Vec<String>)],
    scale: u32,
}

impl Measures<'_> {
    fn geometry(&self, plan: Plan, fonts: &mut Text) -> Geometry {
        let Self {
            config,
            names,
            clocks,
            scale,
        } = *self;
        let smaller = |font: &Font| Font {
            family: font.family.clone(),
            size: (font.size * plan.smaller).max(font.size.min(SMALLEST)),
        };
        let used = [&config.font, &config.header_font, &config.weekday_font].map(smaller);
        let [day_font, title_font, name_font] = &used;
        // The room around the text goes faster than the text.
        let padding = |value: i32| (value as f32 * plan.smaller * plan.smaller).round() as i32;
        let padding = (padding(CELL_PADDING.0), padding(CELL_PADDING.1));
        let font = fonts.line_metrics(day_font);
        let header_font = fonts.line_metrics(title_font);
        let weekday_font = fonts.line_metrics(name_font);
        let border = config.background.map_or(0, |b| b.border_width as i32);
        let [x, y] = Background::popup_padding(config.background, config.padding, i32::MAX);
        let line = i32::from(config.grid);
        let step = if config.grid { PITCH_STEP } else { 1 };
        let one = plan.months == Months::One;
        let weeks = plan.weeks && config.week_numbers.is_some();

        let mut cell = ["00", "88"]
            .iter()
            .map(|text| width(fonts, text, day_font, scale))
            .max()
            .unwrap_or(0);
        let first = config.first_weekday.unwrap_or(names.first_weekday);
        for n in 0..7 {
            let name = weekday_name(plan.weekdays, names, first.wrapping_add(n));
            cell = cell.max(width(fonts, &name, name_font, scale));
        }
        let columns = 7 + i32::from(weeks);
        // No year is wider than this in a font with digits of one width.
        let widest_title = match plan.months {
            Months::One => (1..=12)
                .map(|month| {
                    let text = title(names, Month { year: 8888, month });
                    width(fonts, &text, title_font, scale)
                })
                .max()
                .unwrap_or(0),
            Months::Three => width(fonts, "8888 \u{2013} 8888", title_font, scale),
            Months::Twelve => width(fonts, "8888", title_font, scale),
        };
        let caption_width = match one {
            true => 0,
            false => names
                .titles
                .iter()
                .map(|name| width(fonts, name, title_font, scale) + padding.0)
                .max()
                .unwrap_or(0),
        };
        let mut clock_width = 0;
        for (label, times) in clocks {
            let label = width(fonts, label, day_font, scale);
            let time = times
                .iter()
                .map(|time| width(fonts, time, day_font, scale))
                .max()
                .unwrap_or(0);
            clock_width = clock_width.max(label + CLOCK_GAP + time + 2 * CLOCK_INSET);
        }

        let across = plan.across;
        let down = (plan.months.count() + across - 1) / across;
        let table = |column: i32| columns * column + line;
        let total =
            |column: i32| (across - 1) * up(table(column) + BLOCK_GAP, step) + table(column);
        let mut column = up(cell + padding.0 + line, step);
        // The arrows are a column wide each.
        let header_width = |column: i32| widest_title + padding.0 + 2 * column;
        while total(column) < header_width(column).max(clock_width) || table(column) < caption_width
        {
            column += step;
        }
        let width = table(column);
        let total = total(column);
        let row = up(font.height + padding.1 + line, step);
        let weekday_row = match plan.weekdays {
            Weekdays::None => 0,
            _ => up(weekday_font.height + padding.1 + line, step),
        };
        // The table starts a multiple of the step below the edge, as its columns do beside it,
        // so that horizontal and vertical lines round alike.
        let header = up(header_font.height + 2 * padding.1 + GAP, step) - GAP;
        let edge = (border + x, border + y);
        let top = edge.1 + header + GAP;
        let clock_row = font.height + 2;
        let caption = if one {
            0
        } else {
            up(header_font.height + padding.1, step)
        };
        let block = caption + weekday_row + ROWS as i32 * row + line;
        let pitch = (up(width + BLOCK_GAP, step), up(block + BLOCK_GAP, step));
        let below = top + (down - 1) * pitch.1 + block;
        let mut height = below + edge.1;
        if !clocks.is_empty() {
            height += GAP + clocks.len() as i32 * clock_row;
        }
        // Once, under the middle.
        let clocks_width = if one {
            total
        } else {
            width.max(clock_width).min(total)
        };
        let clocks = (
            edge.0 + (total - clocks_width) / 2,
            clocks_width,
            below + GAP,
        );
        Geometry {
            size: (total + 2 * edge.0, height),
            months: plan.months,
            across,
            weeks,
            weekdays: plan.weekdays,
            first,
            edge: edge.0,
            line,
            width,
            column,
            columns,
            header,
            top,
            weekday_row,
            row,
            clock_row,
            caption,
            pitch,
            total,
            clocks,
            fonts: used,
            font,
            header_font,
            weekday_font,
        }
    }
}

/// Measures everything of one month once, which is as large as configured whatever the room.
/// `clocks` has each further clock's label and texts that are as wide as its time can get.
pub fn geometry(
    config: &config::Calendar,
    names: &Names,
    clocks: &[(&str, Vec<String>)],
    scale: u32,
    fonts: &mut Text,
) -> Geometry {
    let measures = Measures {
        config,
        names,
        clocks,
        scale,
    };
    let plan = Plan {
        months: Months::One,
        across: 1,
        weeks: true,
        weekdays: config.weekdays,
        smaller: 1.0,
    };
    measures.geometry(plan, fonts)
}

/// The geometry of `months` within `room`, the logical pixels beside the bar. Several months
/// are first arranged in other columns, then lose the week numbers, then get smaller text, then
/// shorter names of the weekdays. If even that is too large, fewer months are shown: of a year
/// three, and else one.
pub fn fit(
    config: &config::Calendar,
    names: &Names,
    clocks: &[(&str, Vec<String>)],
    scale: u32,
    fonts: &mut Text,
    months: Months,
    room: (i32, i32),
) -> Geometry {
    let measures = Measures {
        config,
        names,
        clocks,
        scale,
    };
    let ways: &[(Months, &[i32])] = match months {
        Months::One => &[],
        Months::Three => &[(Months::Three, &[3, 1])],
        Months::Twelve => &[(Months::Twelve, &[4, 3, 6, 2]), (Months::Three, &[3, 1])],
    };
    let shorter: &[Weekdays] = match config.weekdays {
        Weekdays::Long => &[Weekdays::Long, Weekdays::Short, Weekdays::Single],
        Weekdays::Short => &[Weekdays::Short, Weekdays::Single],
        Weekdays::Single => &[Weekdays::Single],
        Weekdays::None => &[Weekdays::None],
    };
    let sizes = [(true, 1.0), (false, 1.0)];
    let sizes: Vec<_> = sizes
        .into_iter()
        .chain(SMALLER.map(|s| (false, s)))
        .collect();
    for &(months, columns) in ways {
        for &weekdays in shorter {
            for &(weeks, smaller) in &sizes {
                for &across in columns {
                    let plan = Plan {
                        months,
                        across,
                        weeks,
                        weekdays,
                        smaller,
                    };
                    let at = measures.geometry(plan, fonts);
                    if at.size.0 <= room.0 && at.size.1 <= room.1 {
                        return at;
                    }
                }
            }
        }
    }
    geometry(config, names, clocks, scale, fonts)
}

impl Geometry {
    /// The inside of the cell of `column`, of a month whose left edge is at `left`, whose line
    /// is at `top`.
    fn cell(&self, left: i32, column: i32, top: i32, pitch: i32) -> Rect {
        Rect {
            x: left + column * self.column + self.line,
            y: top + self.line,
            width: self.column - self.line,
            height: pitch - self.line,
        }
    }
}

/// A line of text in the middle of `rect`.
fn text(
    rect: Rect,
    line: String,
    font: &Font,
    metrics: LineMetrics,
    color: Color,
    align: Align,
) -> Op {
    Op::Text {
        rect,
        text: line,
        font: font.clone(),
        color,
        align,
        baseline: (rect.height - metrics.height) / 2 + metrics.ascent,
    }
}

fn boxed(scene: &mut Scene, rect: Rect, background: Option<Background>, state: State) {
    if let Some(background) = background {
        scene.push(Op::Box {
            rect,
            paint: background.paint(state),
            border_width: background.border_width,
            radius: background.radius,
        });
    }
}

/// The title over `months`.
fn heading(names: &Names, at: &Geometry, months: &[Month]) -> String {
    match (at.months, months) {
        (Months::One, [month, ..]) => title(names, *month),
        (_, [first, .., last]) if first.year != last.year => {
            format!("{} \u{2013} {}", first.year, last.year)
        }
        (_, months) => months
            .first()
            .map_or_else(String::new, |m| m.year.to_string()),
    }
}

/// The scene of `page`, placed by `at`.
pub fn view(config: &config::Calendar, names: &Names, at: &Geometry, page: &Page<'_>) -> View {
    let mut scene = Scene::new();
    let mut hits = Vec::new();
    let whole = Rect {
        x: 0,
        y: 0,
        width: at.size.0,
        height: at.size.1,
    };
    boxed(&mut scene, whole, config.background, State::Normal);
    let hovered = |hit| page.hover == Some(hit);
    let months = at.months.shown(page.month);

    // The title between the arrows.
    let edge_y = at.top - GAP - at.header;
    let header = Rect {
        x: at.edge,
        y: edge_y,
        width: at.total,
        height: at.header,
    };
    boxed(&mut scene, header, config.header_background, State::Normal);
    let arrow = |x| Rect {
        x,
        width: at.column,
        ..header
    };
    let previous = arrow(header.x);
    let next = arrow(header.x + header.width - at.column);
    let middle = Rect {
        x: header.x + at.column,
        width: header.width - 2 * at.column,
        ..header
    };
    let name = match page.copied {
        Some((_, copied)) => copied.to_owned(),
        None => heading(names, at, &months),
    };
    for (rect, hit, label) in [
        (previous, Hit::Previous, "‹".to_owned()),
        (next, Hit::Next, "›".to_owned()),
        (middle, Hit::Title, name),
    ] {
        if hovered(hit) {
            boxed(&mut scene, rect, config.hover_background, State::Hover);
        }
        scene.push(text(
            rect,
            label,
            &at.fonts[1],
            at.header_font,
            config.color,
            Align::Center,
        ));
        hits.push((rect, hit));
    }

    for (n, month) in months.iter().enumerate() {
        let n = n as i32;
        let x = at.edge + n % at.across * at.pitch.0;
        let y = at.top + n / at.across * at.pitch.1;
        if at.caption > 0 {
            let caption = Rect {
                x,
                y,
                width: at.width,
                height: at.caption,
            };
            scene.push(text(
                caption,
                names.titles[month.month as usize - 1].to_owned(),
                &at.fonts[1],
                at.header_font,
                config.color,
                Align::Center,
            ));
        }
        let corner = (x, y + at.caption);
        table(
            &mut scene, &mut hits, config, names, at, page, *month, corner,
        );
    }

    let (left, width, mut y) = at.clocks;
    for (label, time) in page.clocks {
        let rect = Rect {
            x: left + CLOCK_INSET,
            y,
            width: width - 2 * CLOCK_INSET,
            height: at.clock_row,
        };
        for (line, color, align) in [
            (*label, config.week_color, Align::Left),
            (time.as_str(), config.color, Align::Right),
        ] {
            scene.push(text(
                rect,
                line.to_owned(),
                &at.fonts[0],
                at.font,
                color,
                align,
            ));
        }
        y += at.clock_row;
    }
    View { scene, hits }
}

/// The table of one month, with its top left corner at `corner`.
#[allow(clippy::too_many_arguments)]
fn table(
    scene: &mut Scene,
    hits: &mut Vec<(Rect, Hit)>,
    config: &config::Calendar,
    names: &Names,
    at: &Geometry,
    page: &Page<'_>,
    month: Month,
    (left, top): (i32, i32),
) {
    let [font, _, weekday_font] = &at.fonts;
    // Several months leave the days of their neighbours empty.
    let alone = at.months == Months::One;
    let own = |day: Date| Month::of(day) == month && day.year() == month.year;
    let days = grid(month, at.first);
    let weeks = i32::from(at.weeks);
    let days_top = top + at.weekday_row;
    let table = Rect {
        x: left,
        y: top,
        width: at.width,
        height: at.weekday_row + ROWS as i32 * at.row + at.line,
    };
    if at.weekday_row > 0 {
        let row = Rect {
            height: at.weekday_row + at.line,
            ..table
        };
        boxed(scene, row, config.label_background, State::Normal);
        for n in 0..7 {
            let day = at.first.wrapping_add(n);
            let color = if config.weekend.contains(&day) {
                config.weekend_color
            } else {
                config.color
            };
            scene.push(text(
                at.cell(left, weeks + n, top, at.weekday_row),
                weekday_name(at.weekdays, names, day),
                weekday_font,
                at.weekday_font,
                color,
                Align::Center,
            ));
        }
    }
    if let Some(numbering) = config.week_numbers.filter(|_| at.weeks) {
        let column = Rect {
            y: days_top,
            width: at.column + at.line,
            height: ROWS as i32 * at.row + at.line,
            ..table
        };
        boxed(scene, column, config.label_background, State::Normal);
        for (n, row) in days.chunks(7).enumerate() {
            if !alone && !row.iter().flatten().any(|day| own(*day)) {
                continue;
            }
            if let Some(week) = row_week(numbering, row, at.first) {
                scene.push(text(
                    at.cell(left, 0, days_top + n as i32 * at.row, at.row),
                    week.to_string(),
                    font,
                    at.font,
                    config.week_color,
                    Align::Center,
                ));
            }
        }
    }

    for (n, day) in days.iter().enumerate() {
        let Some(day) = *day else {
            continue;
        };
        let ours = own(day);
        if !alone && !ours {
            continue;
        }
        let (row, column) = (n as i32 / 7, n as i32 % 7);
        let rect = at.cell(left, weeks + column, days_top + row * at.row, at.row);
        if day == page.today {
            boxed(scene, rect, config.today_background, State::Normal);
        }
        let copied = page.copied.is_some_and(|(copied, _)| copied == day);
        if let Some(hover) = config.hover_background
            && (copied || page.hover == Some(Hit::Day(day)))
        {
            // Over today's mark, which shows through.
            let paint = Paint {
                fill: hover.hover.fill,
                border: if copied {
                    hover.pressed.border
                } else {
                    hover.hover.border
                },
            };
            scene.push(Op::Box {
                rect,
                paint,
                border_width: hover.border_width.max(u32::from(copied)),
                radius: hover.radius,
            });
        }
        let color = if !ours {
            config.dimmed_color
        } else if config.weekend.contains(&day.weekday()) {
            config.weekend_color
        } else {
            config.color
        };
        scene.push(text(
            rect,
            day.day().to_string(),
            font,
            at.font,
            color,
            Align::Center,
        ));
        hits.push((rect, Hit::Day(day)));
    }

    if at.line > 0 {
        let paint = Paint {
            fill: config.grid_color,
            border: Color::TRANSPARENT,
        };
        let mut line = |rect| {
            scene.push(Op::Box {
                rect,
                paint,
                border_width: 0,
                radius: 0,
            });
        };
        // Lines around round boxes would show their square corners behind the curves.
        if let Some(labels) = config.label_background.filter(|b| b.radius > 0) {
            between(at, table, labels.border_width as i32, line);
            return;
        }
        let weekday = (at.weekday_row > 0).then_some(at.weekday_row);
        let rows = weekday.into_iter().chain([at.row; ROWS]);
        let mut y = top;
        for pitch in rows {
            line(Rect {
                y,
                height: at.line,
                ..table
            });
            // Between the horizontal lines, so that no translucent pixel is painted twice.
            for column in 0..=at.columns {
                line(Rect {
                    x: left + column * at.column,
                    y: y + at.line,
                    width: at.line,
                    height: pitch - at.line,
                });
            }
            y += pitch;
        }
        line(Rect {
            y,
            height: at.line,
            ..table
        });
    }
}

/// The grid beside labels in round boxes: only the lines between cells, none around `table` nor
/// along the boxes, whose borders are `border` wide.
fn between(at: &Geometry, table: Rect, border: i32, mut line: impl FnMut(Rect)) {
    let inset = border.max(at.line);
    let days_top = table.y + at.weekday_row;
    let weeks = i32::from(at.weeks);
    if at.weekday_row > 0 {
        for column in 1..at.columns {
            line(Rect {
                x: table.x + column * at.column,
                y: table.y + inset,
                width: at.line,
                height: at.weekday_row + at.line - 2 * inset,
            });
        }
    }
    let days = table.x + weeks * at.column + at.line;
    for row in 0..ROWS as i32 {
        let y = days_top + row * at.row;
        if row > 0 {
            if at.weeks {
                line(Rect {
                    x: table.x + inset,
                    y,
                    width: at.column + at.line - 2 * inset,
                    height: at.line,
                });
            }
            line(Rect {
                x: days,
                y,
                width: table.x + at.width - at.line - days,
                height: at.line,
            });
        }
        for column in weeks + 1..at.columns {
            line(Rect {
                x: table.x + column * at.column,
                y: y + at.line,
                width: at.line,
                height: at.row - at.line,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::config::Config;
    use crate::paint::physical;

    fn physical_width(rect: Rect, scale: u32) -> i32 {
        physical(rect.x + rect.width, scale) - physical(rect.x, scale)
    }

    fn page(month: Month) -> Page<'static> {
        Page {
            month,
            today: date(2026, 12, 24),
            hover: None,
            copied: None,
            clocks: &[],
        }
    }

    fn texts(view: &View) -> Vec<&str> {
        view.scene
            .iter()
            .filter_map(|op| match op {
                Op::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    fn days(view: &View) -> Vec<(Rect, Date)> {
        view.hits
            .iter()
            .filter_map(|(rect, hit)| match hit {
                Hit::Day(day) => Some((*rect, *day)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn every_month_is_laid_out_in_the_same_places() {
        let config = Config::default().calendar;
        let names = Names::find("de_DE").unwrap();
        let mut fonts = Text::default();
        for scale in [120, 150, 180, 240] {
            let at = geometry(&config, &names, &[], scale, &mut fonts);
            let month = Month {
                year: 2026,
                month: 1,
            };
            let first = view(&config, &names, &at, &page(month));
            let cells = |view: &View| days(view).iter().map(|d| d.0).collect::<Vec<_>>();
            for by in [1, 5, 8, 11, -24000, 100_000] {
                let other = view(&config, &names, &at, &page(month.plus(by)));
                assert!(other.hits.len() >= 3 + 31);
                let other = cells(&other);
                assert!(other.iter().all(|cell| cells(&first).contains(cell)));
            }
            for (rect, _) in &first.hits {
                assert!(rect.x >= 0 && rect.x + rect.width <= at.size.0, "{rect:?}");
                assert!(rect.y >= 0 && rect.y + rect.height <= at.size.1, "{rect:?}");
            }
            // All lines of the grid are equally wide.
            let lines: Vec<i32> = first
                .scene
                .iter()
                .filter_map(|op| match op {
                    Op::Box {
                        rect,
                        border_width: 0,
                        ..
                    } if rect.width == 1 => Some(physical_width(*rect, scale)),
                    _ => None,
                })
                .collect();
            let flat = first.scene.iter().filter_map(|op| match op {
                Op::Box {
                    rect,
                    border_width: 0,
                    ..
                } if rect.height == 1 => {
                    Some(physical(rect.y + 1, scale) - physical(rect.y, scale))
                }
                _ => None,
            });
            let lines: Vec<i32> = lines.into_iter().chain(flat).collect();
            assert!(lines.len() > 8);
            assert!(lines.windows(2).all(|w| w[0] == w[1]), "{scale}: {lines:?}");
        }
    }

    #[test]
    fn beside_round_labels_the_grid_has_no_outer_lines() {
        let names = Names::find("en_US").unwrap();
        let month = Month {
            year: 2026,
            month: 12,
        };
        for (weeks, weekdays) in [(true, true), (true, false), (false, true), (false, false)] {
            let mut config = Config::default().calendar;
            if !weeks {
                config.week_numbers = None;
            }
            if !weekdays {
                config.weekdays = Weekdays::None;
            }
            let at = geometry(&config, &names, &[], 120, &mut Text::default());
            let mut lines = |radius| -> Vec<Rect> {
                config.label_background.as_mut().unwrap().radius = radius;
                let drawn = view(&config, &names, &at, &page(month)).scene;
                let of_grid = |op: &Op| match op {
                    Op::Box { rect, paint, .. } if paint.fill == config.grid_color => Some(*rect),
                    _ => None,
                };
                drawn.iter().filter_map(of_grid).collect()
            };
            let table = Rect {
                x: at.edge,
                y: at.top,
                width: at.width,
                height: at.weekday_row + ROWS as i32 * at.row + 1,
            };
            let (right, bottom) = (table.x + table.width, table.y + table.height);
            // Square labels keep the frame.
            let square = lines(0);
            assert!(square.contains(&Rect { height: 1, ..table }));
            assert!(square.iter().any(|l| l.x == table.x && l.width == 1));
            let round = lines(6);
            assert!(round.iter().all(|l| l.width > 0 && l.height > 0));
            for l in &round {
                let at = format!("{weeks} {weekdays}: {l:?} of {table:?}");
                assert!(l.x > table.x && l.x + l.width < right, "{at}");
                assert!(l.y > table.y && l.y + l.height < bottom, "{at}");
            }
            // Between all rows and columns of days there is still one.
            let left = table.x + i32::from(weeks) * at.column;
            let days = table.y + at.weekday_row;
            for row in 1..ROWS as i32 {
                let y = days + row * at.row;
                assert!(round.iter().any(|l| l.y == y && l.x == left + 1));
            }
            for column in 1..7 {
                let x = left + column * at.column;
                assert!(round.iter().any(|l| l.x == x && l.y == days + 1));
            }
            // None along the borders of the boxes.
            if weekdays {
                assert!(!round.iter().any(|l| l.y == days && l.height == 1));
            }
            if weeks {
                assert!(!round.iter().any(|l| l.x == left && l.y > days));
            }
        }
    }

    #[test]
    fn the_german_page_of_december_2026() {
        let mut config = Config::default().calendar;
        config.weekdays = Weekdays::Single;
        let names = Names::find("de_DE").unwrap();
        let at = geometry(&config, &names, &[], 120, &mut Text::default());
        let month = Month {
            year: 2026,
            month: 12,
        };
        let view = view(&config, &names, &at, &page(month));
        let texts = texts(&view);
        let head = ["‹", "›", "Dezember 2026", "M", "D", "M", "D", "F", "S", "S"];
        assert_eq!(texts[..10], head);
        assert_eq!(texts[10..16], ["49", "50", "51", "52", "53", "1"]);
        assert_eq!(texts[16..19], ["30", "1", "2"]);
        // Each hit is where its day is drawn.
        let (rect, day) = days(&view)[24];
        assert_eq!(day, date(2026, 12, 24));
        let x = f64::from(rect.x) + 1.0;
        let y = f64::from(rect.y) + 1.0;
        assert_eq!(view.hit(x, y), Some(Hit::Day(day)));
        assert_eq!(view.hit(-1.0, 0.0), None);
    }

    #[test]
    fn colours_marks_and_the_copied_text() {
        let config = Config::default().calendar;
        let names = Names::english();
        let at = geometry(&config, &names, &[], 120, &mut Text::default());
        let month = Month {
            year: 2026,
            month: 12,
        };
        let mut shown = page(month);
        shown.copied = Some((date(2026, 12, 3), "03.12.2026"));
        let view = view(&config, &names, &at, &shown);
        assert!(texts(&view).contains(&"03.12.2026"));
        assert!(!texts(&view).contains(&"December 2026"));
        let color = |day: &str| {
            view.scene
                .iter()
                .filter_map(|op| match op {
                    Op::Text { text, color, .. } if text == day => Some(*color),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        // 30 November, dimmed, and 30 December, a Wednesday.
        assert_eq!(color("30"), [config.dimmed_color, config.color]);
        // Sunday the 27th.
        assert_eq!(color("27"), [config.weekend_color]);
        let today = config.today_background.unwrap().normal;
        let marked: Vec<Rect> = view
            .scene
            .iter()
            .filter_map(|op| match op {
                Op::Box { rect, paint, .. } if *paint == today => Some(*rect),
                _ => None,
            })
            .collect();
        let cell = days(&view).iter().find(|d| d.1 == shown.today).unwrap().0;
        assert_eq!(marked, [cell]);
    }

    fn fitted(months: Months, room: (i32, i32), scale: u32) -> Geometry {
        let config = Config::default().calendar;
        fit(
            &config,
            &Names::english(),
            &[],
            scale,
            &mut Text::default(),
            months,
            room,
        )
    }

    /// Everything is within the popup, which is within `room`, and no two days overlap.
    fn check(at: &Geometry, room: (i32, i32), month: Month) {
        assert!(at.size.0 <= room.0 && at.size.1 <= room.1, "{:?}", at.size);
        let config = Config::default().calendar;
        let shown = view(&config, &Names::english(), at, &page(month));
        let cells = days(&shown);
        for (rect, _) in &shown.hits {
            assert!(rect.x >= 0 && rect.x + rect.width <= at.size.0, "{rect:?}");
            assert!(rect.y >= 0 && rect.y + rect.height <= at.size.1, "{rect:?}");
        }
        for (n, (a, _)) in cells.iter().enumerate() {
            for (b, _) in &cells[n + 1..] {
                let apart = a.x + a.width <= b.x
                    || b.x + b.width <= a.x
                    || a.y + a.height <= b.y
                    || b.y + b.height <= a.y;
                assert!(apart, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn three_months_hold_their_own_days_only() {
        let at = fitted(Months::Three, (1880, 1000), 120);
        assert_eq!((at.months, at.across, at.weeks), (Months::Three, 3, true));
        let month = Month {
            year: 2026,
            month: 12,
        };
        check(&at, (1880, 1000), month);
        let config = Config::default().calendar;
        let shown = view(&config, &Names::english(), &at, &page(month));
        let days: Vec<Date> = days(&shown).iter().map(|d| d.1).collect();
        assert_eq!(days.len(), 30 + 31 + 31);
        assert_eq!(days.first(), Some(&date(2026, 11, 1)));
        assert_eq!(days.last(), Some(&date(2027, 1, 31)));
        let texts = texts(&shown);
        assert_eq!(texts[2], "2026 \u{2013} 2027");
        for name in ["November", "December", "January"] {
            assert!(texts.contains(&name), "{name}");
        }
        // No number for a row without a day of its month, of which November and December, in
        // weeks from Sunday, have one each.
        let weeks = shown
            .scene
            .iter()
            .filter(|op| matches!(op, Op::Text { color, .. } if *color == config.week_color));
        assert_eq!(weeks.count(), 5 + 5 + 6);
        // Today is marked once.
        let today = config.today_background.unwrap().normal;
        let marks = shown
            .scene
            .iter()
            .filter(|op| matches!(op, Op::Box { paint, .. } if *paint == today));
        assert_eq!(marks.count(), 1);
    }

    #[test]
    fn a_year_takes_the_columns_that_there_is_room_for() {
        let month = Month {
            year: 2026,
            month: 5,
        };
        for (room, across, weeks) in [
            ((1880, 1040), 4, true),
            // Too high for three rows of months, wide enough for two.
            ((1880, 450), 6, true),
            // Too narrow for four.
            ((960, 1040), 3, true),
        ] {
            let at = fitted(Months::Twelve, room, 120);
            let found = (at.months, at.across, at.weeks);
            assert_eq!(found, (Months::Twelve, across, weeks), "{room:?}");
            check(&at, room, month);
            let config = Config::default().calendar;
            let shown = view(&config, &Names::english(), &at, &page(month));
            assert_eq!(days(&shown).len(), 365);
            assert_eq!(texts(&shown)[2], "2026");
        }
    }

    #[test]
    fn a_small_room_costs_the_week_numbers_and_then_the_size_of_the_text() {
        let month = Month {
            year: 2028,
            month: 2,
        };
        let full = fitted(Months::Twelve, (4000, 4000), 120);
        let mut seen = Vec::new();
        for scale in [120, 180, 240] {
            for room in [(1238, 720), (982, 600), (811, 480), (598, 360)] {
                let at = fitted(Months::Twelve, room, scale);
                assert_eq!(at.months, Months::Twelve, "{room:?} at {scale}");
                check(&at, room, month);
                seen.push((at.weeks, at.fonts[0].size < full.fonts[0].size));
                assert!(at.fonts.iter().all(|font| font.size >= SMALLEST));
            }
        }
        assert!(seen.contains(&(true, false)), "{seen:?}");
        assert!(seen.contains(&(false, true)), "{seen:?}");
        assert!(!seen.contains(&(true, true)));
    }

    #[test]
    fn what_does_not_fit_at_all_shows_fewer_months() {
        let month = Month {
            year: 2026,
            month: 12,
        };
        let at = fitted(Months::Twelve, (560, 250), 120);
        assert_eq!(at.months, Months::Three);
        check(&at, (560, 250), month);
        // Three on top of each other where there is no width for them.
        let at = fitted(Months::Three, (300, 700), 120);
        assert_eq!((at.months, at.across), (Months::Three, 1));
        check(&at, (300, 700), month);
        let config = Config::default().calendar;
        let one = geometry(&config, &Names::english(), &[], 120, &mut Text::default());
        for months in [Months::One, Months::Three, Months::Twelve] {
            assert_eq!(fitted(months, (100, 100), 120), one);
        }
        // One month is never made smaller.
        assert_eq!(fitted(Months::One, (1, 1), 120), one);
    }

    #[test]
    fn long_names_and_further_clocks_fit() {
        let config = Config::default().calendar;
        let long = "Somewhere far away with a long name".to_owned();
        let clocks = [(long.as_str(), vec!["00:00:00".to_owned()])];
        let mut fonts = Text::default();
        for locale in ["el_GR", "pt_BR", "de_DE"] {
            let names = Names::find(locale).unwrap();
            for months in [Months::Three, Months::Twelve] {
                let at = fit(
                    &config,
                    &names,
                    &clocks,
                    150,
                    &mut fonts,
                    months,
                    (982, 600),
                );
                assert_eq!(at.months, months, "{locale}");
                assert!(
                    at.size.0 <= 982 && at.size.1 <= 600,
                    "{locale} {:?}",
                    at.size
                );
                let (left, width, top) = at.clocks;
                assert!(left >= 0 && left + width <= at.size.0);
                assert!(top + at.clock_row <= at.size.1);
                for name in names.titles {
                    assert!(super::width(&mut fonts, name, &at.fonts[1], 150) <= at.width);
                }
            }
        }
    }

    #[test]
    fn without_weeks_weekdays_and_grid_and_with_clocks() {
        let mut config = Config::default().calendar;
        let names = Names::english();
        let mut fonts = Text::default();
        let full = geometry(&config, &names, &[], 120, &mut fonts);
        (config.week_numbers, config.weekdays, config.grid) = (None, Weekdays::None, false);
        let bare = geometry(&config, &names, &[], 120, &mut fonts);
        assert!(bare.size.0 < full.size.0 && bare.size.1 < full.size.1);
        let month = Month {
            year: 2026,
            month: 12,
        };
        let shown = view(&config, &names, &bare, &page(month));
        assert_eq!(texts(&shown).len(), 3 + 42);

        let long = "Somewhere far away with a long name".to_owned();
        let clocks = [(long.as_str(), vec!["00:00:00".to_owned()])];
        let wide = geometry(&config, &names, &clocks, 120, &mut fonts);
        assert!(wide.size.0 > bare.size.0 && wide.size.1 > bare.size.1);
        let times = [(long.as_str(), "12:34:56".to_owned())];
        let mut with = page(month);
        with.clocks = &times;
        assert!(texts(&view(&config, &names, &wide, &with)).contains(&"12:34:56"));
    }
    #[test]
    fn days_keep_clear_of_round_corners() {
        let names = Names::find("de_DE").unwrap();
        let size = |radius| {
            let mut config = Config::default().calendar;
            let mut background = config.background.unwrap_or_default();
            background.radius = radius;
            config.background = Some(background);
            let at = geometry(&config, &names, &[], 120, &mut Text::default());
            at.size
        };
        assert_eq!(size(8), size(0));
        assert!(size(30).0 > size(0).0 && size(30).1 > size(0).1);
    }
}
