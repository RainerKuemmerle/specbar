//! What the calendar looks like, apart from Wayland: its size, which does not change with the
//! month, the scene of a month and what can be clicked.

use jiff::civil::{Date, Weekday};

use super::{Month, ROWS, grid, row_week};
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

/// Measures everything once. `clocks` has each further clock's label and texts that are as wide
/// as its time can get.
pub fn geometry(
    config: &config::Calendar,
    names: &Names,
    clocks: &[(&str, Vec<String>)],
    scale: u32,
    fonts: &mut Text,
) -> Geometry {
    let font = fonts.line_metrics(&config.font);
    let header_font = fonts.line_metrics(&config.header_font);
    let weekday_font = fonts.line_metrics(&config.weekday_font);
    let border = config.background.map_or(0, |b| b.border_width as i32);
    let [x, y] = config.padding.map(|p| p as i32);
    let line = i32::from(config.grid);
    let step = if config.grid { PITCH_STEP } else { 1 };

    let mut cell = ["00", "88"]
        .iter()
        .map(|text| width(fonts, text, &config.font, scale))
        .max()
        .unwrap_or(0);
    let first = config.first_weekday.unwrap_or(names.first_weekday);
    for n in 0..7 {
        let name = weekday_name(config.weekdays, names, first.wrapping_add(n));
        cell = cell.max(width(fonts, &name, &config.weekday_font, scale));
    }
    let columns = 7 + i32::from(config.week_numbers.is_some());
    let widest_title = (1..=12)
        .map(|month| {
            // No year is wider than this in a font with digits of one width.
            let text = title(names, Month { year: 8888, month });
            width(fonts, &text, &config.header_font, scale)
        })
        .max()
        .unwrap_or(0);
    let mut clock_width = 0;
    for (label, times) in clocks {
        let label = width(fonts, label, &config.font, scale);
        let time = times
            .iter()
            .map(|time| width(fonts, time, &config.font, scale))
            .max()
            .unwrap_or(0);
        clock_width = clock_width.max(label + CLOCK_GAP + time + 2 * CLOCK_INSET);
    }

    let mut column = up(cell + CELL_PADDING.0 + line, step);
    // The arrows are a column wide each.
    let header_width = |column: i32| widest_title + CELL_PADDING.0 + 2 * column;
    while columns * column + line < header_width(column).max(clock_width) {
        column += step;
    }
    let width = columns * column + line;
    let row = up(font.height + CELL_PADDING.1 + line, step);
    let weekday_row = match config.weekdays {
        Weekdays::None => 0,
        _ => up(weekday_font.height + CELL_PADDING.1 + line, step),
    };
    // The table starts a multiple of the step below the edge, as its columns do beside it, so
    // that horizontal and vertical lines round alike.
    let header = up(header_font.height + 2 * CELL_PADDING.1 + GAP, step) - GAP;
    let edge = (border + x, border + y);
    let top = edge.1 + header + GAP;
    let clock_row = font.height + 2;
    let mut height = top + weekday_row + ROWS as i32 * row + line + edge.1;
    if !clocks.is_empty() {
        height += GAP + clocks.len() as i32 * clock_row;
    }
    Geometry {
        size: (width + 2 * edge.0, height),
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
        font,
        header_font,
        weekday_font,
    }
}

impl Geometry {
    /// The inside of the cell of `column` whose line is at `top`.
    fn cell(&self, column: i32, top: i32, pitch: i32) -> Rect {
        Rect {
            x: self.edge + column * self.column + self.line,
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
        });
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

    // The title between the arrows.
    let edge_y = at.top - GAP - at.header;
    let header = Rect {
        x: at.edge,
        y: edge_y,
        width: at.width,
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
        None => title(names, page.month),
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
            &config.header_font,
            at.header_font,
            config.color,
            Align::Center,
        ));
        hits.push((rect, hit));
    }

    let days = grid(page.month, at.first);
    let weeks = i32::from(config.week_numbers.is_some());
    let days_top = at.top + at.weekday_row;
    let table = Rect {
        x: at.edge,
        y: at.top,
        width: at.width,
        height: at.weekday_row + ROWS as i32 * at.row + at.line,
    };
    if at.weekday_row > 0 {
        let row = Rect {
            height: at.weekday_row + at.line,
            ..table
        };
        boxed(&mut scene, row, config.label_background, State::Normal);
        for n in 0..7 {
            let day = at.first.wrapping_add(n);
            let color = if config.weekend.contains(&day) {
                config.weekend_color
            } else {
                config.color
            };
            scene.push(text(
                at.cell(weeks + n, at.top, at.weekday_row),
                weekday_name(config.weekdays, names, day),
                &config.weekday_font,
                at.weekday_font,
                color,
                Align::Center,
            ));
        }
    }
    if let Some(numbering) = config.week_numbers {
        let column = Rect {
            y: days_top,
            width: at.column + at.line,
            height: ROWS as i32 * at.row + at.line,
            ..table
        };
        boxed(&mut scene, column, config.label_background, State::Normal);
        for (n, row) in days.chunks(7).enumerate() {
            if let Some(week) = row_week(numbering, row, at.first) {
                scene.push(text(
                    at.cell(0, days_top + n as i32 * at.row, at.row),
                    week.to_string(),
                    &config.font,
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
        let (row, column) = (n as i32 / 7, n as i32 % 7);
        let rect = at.cell(weeks + column, days_top + row * at.row, at.row);
        let ours = Month::of(day) == page.month && day.year() == page.month.year;
        if day == page.today {
            boxed(&mut scene, rect, config.today_background, State::Normal);
        }
        let copied = page.copied.is_some_and(|(copied, _)| copied == day);
        if let Some(hover) = config.hover_background
            && (copied || hovered(Hit::Day(day)))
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
            &config.font,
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
            });
        };
        let weekday = (at.weekday_row > 0).then_some(at.weekday_row);
        let rows = weekday.into_iter().chain([at.row; ROWS]);
        let mut y = at.top;
        for pitch in rows {
            line(Rect {
                y,
                height: at.line,
                ..table
            });
            // Between the horizontal lines, so that no translucent pixel is painted twice.
            for column in 0..=at.columns {
                line(Rect {
                    x: at.edge + column * at.column,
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

    let mut y = table.y + table.height + GAP;
    for (label, time) in page.clocks {
        let rect = Rect {
            x: at.edge + CLOCK_INSET,
            y,
            width: at.width - 2 * CLOCK_INSET,
            height: at.clock_row,
        };
        for (line, color, align) in [
            (*label, config.week_color, Align::Left),
            (time.as_str(), config.color, Align::Right),
        ] {
            scene.push(text(
                rect,
                line.to_owned(),
                &config.font,
                at.font,
                color,
                align,
            ));
        }
        y += at.clock_row;
    }
    View { scene, hits }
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
}
