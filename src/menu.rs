//! What a tray menu looks like, apart from Wayland: the scene of one level, what is where, and
//! scrolling a menu that is higher than the screen.

use std::rc::Rc;

use crate::asb::Asb;
use crate::config;
use crate::paint::{UNSCALED, physical};
use crate::scene::{Align, Op, Picture, Rect, Scene};
use crate::style::{Background, Color, Paint, State};
use crate::text::{LineMetrics, Text, pixels};
use crate::tray::menu::{Entry, Toggle};

/// Of the whole menu, in logical pixels.
const MIN_WIDTH: i32 = 96;
const MAX_WIDTH: i32 = 480;
const ICON: i32 = 16;
/// The column of marks, icons or arrows.
const COLUMN: i32 = ICON + 6;
/// Around a row's text, above and below.
const ROW_PADDING: i32 = 3;
const SEPARATOR: i32 = 7;
/// Right of the longest label.
const MARGIN: i32 = 8;

/// What is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// By position among the entries of this level.
    Entry(usize),
    ScrollUp,
    ScrollDown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub scene: Scene,
    pub size: (i32, i32),
    /// Only what can be clicked.
    pub hits: Vec<(Rect, Hit)>,
    /// The first entry shown, at most as far as there is something to scroll.
    pub first: usize,
    /// How many entries are shown from there on.
    pub count: usize,
}

impl View {
    pub fn hit(&self, x: f64, y: f64) -> Option<(Rect, Hit)> {
        self.hits.iter().find(|(r, _)| r.contains(x, y)).copied()
    }
}

/// The rows of `entries` that fit into `room` from `first` on, and where the scroll ends.
fn visible(heights: &[i32], room: i32, first: usize) -> (usize, usize) {
    // The furthest scroll still fills the room up to the last entry.
    let mut end = heights.len();
    let mut used = 0;
    while end > 0 && used + heights[end - 1] <= room {
        used += heights[end - 1];
        end -= 1;
    }
    let first = first.min(end.min(heights.len().saturating_sub(1)));
    let mut used = 0;
    let count = heights[first..]
        .iter()
        .take_while(|h| {
            used += **h;
            used <= room
        })
        .count();
    (first, count)
}

struct Columns {
    toggle: i32,
    icon: i32,
    arrow: i32,
}

/// How one level is to be laid out.
#[derive(Clone, Copy, Debug, Default)]
pub struct Params<'a> {
    pub max_height: i32,
    /// The first entry to show.
    pub first: usize,
    /// The entry that is marked.
    pub highlight: Option<usize>,
    pub scale: u32,
    /// That of an earlier view of the same entries: measuring hundreds of labels is too slow to
    /// do on each move of the pointer. Or a given one.
    pub width: Option<i32>,
    /// A line above the entries, such as what was typed; and whether it is only a hint.
    pub header: Option<(&'a str, bool)>,
    /// The height whatever the number of entries, at most `max_height`.
    pub height: Option<i32>,
}

/// Lays one level out.
pub fn view(
    config: &config::Menu,
    entries: &[Entry],
    params: Params<'_>,
    fonts: &mut Text,
) -> View {
    let Params {
        max_height,
        first,
        highlight,
        scale,
        width,
        header,
        height: fixed,
    } = params;
    let metrics = fonts.line_metrics(&config.font);
    let size = pixels(config.font.size) * scale as f32 / UNSCALED as f32;
    let border = config.background.map_or(0, |b| b.border_width as i32);
    let [x, y] = Background::popup_padding(config.background, config.padding, i32::MAX);
    let row = metrics.height.max(ICON) + 2 * ROW_PADDING;
    let heights: Vec<i32> = entries
        .iter()
        .map(|e| if e.separator { SEPARATOR } else { row })
        .collect();
    let has = |test: fn(&Entry) -> bool| entries.iter().any(test);
    let columns = Columns {
        toggle: COLUMN * i32::from(has(|e| e.toggle != Toggle::None)),
        icon: COLUMN * i32::from(has(|e| e.icon_data.is_some() || !e.icon_name.is_empty())),
        arrow: COLUMN * i32::from(has(|e| e.submenu)),
    };
    let edge = border + x;
    let width = width.unwrap_or_else(|| {
        let widest = entries
            .iter()
            .map(|e| fonts.glyphs(&e.label, &config.font, size, |_| {}))
            .max()
            .unwrap_or(0);
        let widest = widest.min(physical(MAX_WIDTH, scale));
        let unscaled = UNSCALED as i32;
        let label = (widest * unscaled + scale as i32 - 1) / scale as i32;
        let fixed = 2 * edge + MARGIN + columns.toggle + columns.icon + columns.arrow;
        (fixed + label).clamp(MIN_WIDTH, MAX_WIDTH)
    });

    // The header and the line below it.
    let above = header.map_or(0, |_| row + SEPARATOR);
    let inside = 2 * (border + y) + above;
    let total: i32 = heights.iter().sum();
    let limit = fixed.map_or(max_height, |height| height.min(max_height));
    let scrolls = total + inside > limit;
    let (first, count, height) = if scrolls {
        // Two rows of the height go to the marks.
        let room = (limit - inside - 2 * row).max(row);
        let (first, count) = visible(&heights, room, first);
        (first, count, limit.max(inside + 3 * row))
    } else {
        (0, entries.len(), fixed.map_or(total + inside, |_| limit))
    };

    let mut scene = Scene::new();
    let mut hits = Vec::new();
    if let Some(background) = config.background {
        scene.push(Op::Box {
            rect: Rect {
                x: 0,
                y: 0,
                width,
                height,
            },
            paint: background.normal,
            border_width: background.border_width,
            radius: background.radius,
        });
    }
    let line = |top: i32| Rect {
        x: edge,
        y: top,
        width: width - 2 * edge,
        height: row,
    };
    let mut top = border + y;
    if let Some((text, hint)) = header {
        let color = if hint {
            config.disabled_color
        } else {
            config.color
        };
        let rect = line(top);
        let inset = Rect {
            x: rect.x + 4,
            width: rect.width - 4,
            ..rect
        };
        scene.push(glyph(config, metrics, inset, text, color, Align::Left));
        scene.push(separator(
            config,
            Rect {
                y: top + row,
                height: SEPARATOR,
                ..rect
            },
        ));
        top += above;
    }
    let mut mark = |scene: &mut Scene, top: i32, text: &str, active: bool, hit: Hit| {
        let rect = line(top);
        let color = if active {
            config.color
        } else {
            config.disabled_color
        };
        scene.push(glyph(config, metrics, rect, text, color, Align::Center));
        if active {
            hits.push((rect, hit));
        }
    };
    if scrolls {
        mark(&mut scene, top, "▲", first > 0, Hit::ScrollUp);
        let more = first + count < entries.len();
        mark(
            &mut scene,
            height - border - y - row,
            "▼",
            more,
            Hit::ScrollDown,
        );
        top += row;
    }

    for (index, entry) in entries.iter().enumerate().skip(first).take(count) {
        let rect = Rect {
            height: heights[index],
            ..line(top)
        };
        top += rect.height;
        if entry.separator {
            scene.push(separator(config, rect));
            continue;
        }
        if entry.enabled {
            hits.push((rect, Hit::Entry(index)));
            if highlight == Some(index)
                && let Some(background) = config.item_background
            {
                scene.push(Op::Box {
                    rect,
                    paint: background.paint(State::Hover),
                    border_width: background.border_width,
                    radius: background.radius,
                });
            }
        }
        let color = if entry.enabled {
            config.color
        } else {
            config.disabled_color
        };
        let mut left = rect.x;
        let cell = |left: i32| Rect {
            x: left + (COLUMN - ICON) / 2,
            y: rect.y + (rect.height - ICON) / 2,
            width: ICON,
            height: ICON,
        };
        match entry.toggle {
            Toggle::None => {}
            Toggle::Check(on) => {
                let outline = cell(left).inset(3, 3);
                scene.push(Op::Box {
                    rect: outline,
                    paint: Paint {
                        fill: Color::default(),
                        border: color,
                    },
                    border_width: 1,
                    radius: 0,
                });
                if on {
                    scene.push(Op::Box {
                        rect: outline.inset(3, 3),
                        paint: Paint {
                            fill: color,
                            border: color,
                        },
                        border_width: 0,
                        radius: 0,
                    });
                }
            }
            Toggle::Radio(on) => {
                let mark = if on { "●" } else { "○" };
                let rect = Rect {
                    x: left,
                    width: COLUMN,
                    ..rect
                };
                scene.push(glyph(config, metrics, rect, mark, color, Align::Center));
            }
        }
        left += columns.toggle;
        let picture = match &entry.icon_data {
            Some(png) => Some(Picture::Png(Rc::clone(png))),
            None if !entry.icon_name.is_empty() => Some(Picture::Named {
                name: entry.icon_name.as_str().into(),
                revision: 0,
            }),
            None => None,
        };
        if let Some(picture) = picture {
            let alpha = if entry.enabled { 100 } else { 40 };
            scene.push(Op::Image {
                rect: cell(left),
                picture,
                adjust: [Asb::new(alpha, 0, 0), Asb::IDENTITY],
                // Dimmed by `adjust` for a disabled entry, as other icons are.
                color: config.color,
            });
        }
        left += columns.icon;
        let text = Rect {
            x: left + 2,
            width: rect.x + rect.width - columns.arrow - left - 2,
            ..rect
        };
        scene.push(glyph(
            config,
            metrics,
            text,
            &entry.label,
            color,
            Align::Left,
        ));
        if entry.submenu {
            let arrow = Rect {
                x: rect.x + rect.width - COLUMN,
                width: COLUMN,
                ..rect
            };
            scene.push(glyph(config, metrics, arrow, "›", color, Align::Center));
        }
    }
    View {
        scene,
        size: (width, height),
        hits,
        first,
        count,
    }
}

/// A thin line across the middle of `rect`.
fn separator(config: &config::Menu, rect: Rect) -> Op {
    Op::Box {
        rect: Rect {
            y: rect.y + rect.height / 2,
            height: 1,
            ..rect
        },
        paint: Paint {
            fill: config.disabled_color,
            border: config.disabled_color,
        },
        border_width: 0,
        radius: 0,
    }
}

/// A line of text in the middle of the height of `rect`.
fn glyph(
    config: &config::Menu,
    metrics: LineMetrics,
    rect: Rect,
    text: &str,
    color: Color,
    align: Align,
) -> Op {
    Op::Text {
        rect,
        text: text.to_owned(),
        font: config.font.clone(),
        color,
        align,
        baseline: (rect.height - metrics.height) / 2 + metrics.ascent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn entry(id: i32, label: &str) -> Entry {
        Entry {
            id,
            label: label.into(),
            enabled: true,
            ..Entry::default()
        }
    }

    #[test]
    fn only_what_can_be_clicked_is_hit() {
        let config = Config::default().menu;
        let entries = [
            entry(1, "one"),
            Entry {
                separator: true,
                ..Entry::default()
            },
            Entry {
                enabled: false,
                ..entry(2, "off")
            },
            Entry {
                submenu: true,
                toggle: Toggle::Check(true),
                icon_name: "x".into(),
                ..entry(3, "more")
            },
        ];
        let mut fonts = Text::default();
        for scale in [120, 180] {
            let params = Params {
                max_height: 800,
                first: 7,
                highlight: Some(0),
                scale,
                ..Params::default()
            };
            let view = view(&config, &entries, params, &mut fonts);
            let hit: Vec<_> = view.hits.iter().map(|(_, h)| *h).collect();
            assert_eq!(hit, [Hit::Entry(0), Hit::Entry(3)]);
            assert_eq!(view.first, 0);
            assert!((MIN_WIDTH..=MAX_WIDTH).contains(&view.size.0));
            let (rect, _) = view.hits[1];
            assert_eq!(view.hit(10.0, f64::from(rect.y + 1)).unwrap().1, hit[1]);
            assert!(rect.y + rect.height <= view.size.1);
            let width = Some(view.size.0);
            let params = Params {
                first: 0,
                width,
                ..params
            };
            let again = super::view(&config, &entries, params, &mut fonts);
            assert_eq!(again, view);
        }
    }

    #[test]
    fn a_long_menu_keeps_to_the_height_and_scrolls_to_the_end() {
        let config = Config::default().menu;
        let entries: Vec<Entry> = (0..100).map(|i| entry(i, "x")).collect();
        let mut fonts = Text::default();
        let params = Params {
            max_height: 300,
            scale: 120,
            ..Params::default()
        };
        let at =
            |first, fonts: &mut Text| view(&config, &entries, Params { first, ..params }, fonts);
        let top = at(0, &mut fonts);
        assert_eq!(top.size.1, 300);
        assert!(top.hits.iter().all(|(r, _)| r.y + r.height <= 300));
        let has = |view: &View, hit| view.hits.iter().any(|(_, h)| *h == hit);
        assert!(!has(&top, Hit::ScrollUp) && has(&top, Hit::ScrollDown));
        let end = at(1000, &mut fonts);
        assert!(has(&end, Hit::ScrollUp) && !has(&end, Hit::ScrollDown));
        assert!(has(&end, Hit::Entry(99)));
        assert!(end.first > 80 && end.first < 100);
        // Even on a screen with no room to speak of.
        let tiny = Params {
            max_height: 10,
            first: 3,
            ..params
        };
        let tiny = view(&config, &entries, tiny, &mut fonts);
        assert!(tiny.size.1 > 0 && has(&tiny, Hit::Entry(3)));
    }

    #[test]
    fn a_header_stands_above_and_a_given_height_is_kept() {
        let config = Config::default().menu;
        let entries: Vec<Entry> = (0..100).map(|i| entry(i, "x")).collect();
        let mut fonts = Text::default();
        let params = Params {
            max_height: 800,
            scale: 120,
            width: Some(200),
            header: Some(("typed", false)),
            height: Some(300),
            ..Params::default()
        };
        let few = view(&config, &entries[..2], params, &mut fonts);
        let many = view(&config, &entries, params, &mut fonts);
        assert_eq!((few.size, many.size), ((200, 300), (200, 300)));
        let text = |view: &View| {
            view.scene.iter().find_map(|op| match op {
                Op::Text { rect, text, .. } if text == "typed" => Some(rect.y),
                _ => None,
            })
        };
        let top = text(&few).unwrap();
        assert!(few.hits.iter().all(|(r, _)| r.y > top));
        assert!(
            many.hits
                .iter()
                .all(|(r, _)| r.y > top && r.y + r.height <= 300)
        );
        assert!(many.count > 0 && many.count < 100);
        assert_eq!(few.count, 2);
    }

    #[test]
    fn scrolling_stops_where_the_last_entry_shows() {
        let heights = [10, 10, 7, 10, 10];
        assert_eq!(visible(&heights, 27, 0), (0, 3));
        assert_eq!(visible(&heights, 27, 9), (2, 3));
        assert_eq!(visible(&heights, 5, 9), (4, 0));
    }
    #[test]
    fn rows_keep_clear_of_round_corners_and_move_only_for_large_ones() {
        let entries = [entry(1, "one"), entry(2, "two")];
        let mut fonts = Text::default();
        let mut at = |radius| {
            let mut config = Config::default().menu;
            let mut background = config.background.unwrap_or_default();
            background.radius = radius;
            config.background = Some(background);
            let params = Params {
                max_height: 800,
                scale: 120,
                ..Params::default()
            };
            let view = view(&config, &entries, params, &mut fonts);
            (view.hits[0].0, view.size)
        };
        let (square, size) = at(0);
        // the padding of the default is enough for these
        for radius in [1, 4, 8] {
            assert_eq!(at(radius), (square, size), "{radius}");
        }
        let (round, larger) = at(30);
        assert_eq!((round.x, round.y), (10, 10));
        assert!(larger.1 > size.1);
    }
}
