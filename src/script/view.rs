//! What a script's panel looks like, apart from Wayland: its size and its scene. Nothing in it
//! reacts to the pointer.

use std::collections::BTreeMap;

use super::panel::{Cell, Panel, Place};
use crate::config::{self, Font};
use crate::scene::{Align, Op, Rect, Scene};
use crate::style::{Background, Color};
use crate::text::Text;

/// Of the content, in logical pixels.
const MIN_WIDTH: i32 = 220;
const MAX_WIDTH: i32 = 480;
/// Above and below a row's content.
const ROW_PADDING: i32 = 1;
/// Between two columns, at least.
const COLUMN_GAP: i32 = 10;
/// Between a cell's glyph and its text.
const GLYPH_GAP: i32 = 4;
/// Inside the panel's padding, left and right.
const INSET: i32 = 4;
const SEPARATOR: i32 = 9;
/// How far a footer widens the panel before it is broken into lines.
const FOOTER_WIDTH: i32 = 360;
/// Sizes against that of the panel's font. A glyph alone is a picture, and larger than one
/// before a text.
const LARGE: f32 = 1.7;
const INLINE_GLYPH: f32 = 1.1;
const GLYPH: f32 = 1.8;
const LARGE_GLYPH: f32 = 2.6;
/// The class of the footer: text of less weight, among the script's `states`.
const DIMMED: &str = "dimmed";

/// The tables of the configuration that say how it looks.
#[derive(Clone, Copy)]
pub struct Looks<'a> {
    pub menu: &'a config::Menu,
    /// The colours of classes.
    pub states: &'a BTreeMap<String, Color>,
    /// The family of glyphs.
    pub glyph_family: &'a str,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub scene: Scene,
    pub size: (i32, i32),
}

/// A part of a cell: what it says, in what, and how wide and high.
struct Part {
    text: String,
    font: Font,
    width: i32,
    height: i32,
    ascent: i32,
}

struct Shaped {
    glyph: Option<Part>,
    text: Option<Part>,
    color: Color,
    place: Place,
}

impl Shaped {
    fn gap(&self) -> i32 {
        i32::from(self.glyph.is_some() && self.text.is_some()) * GLYPH_GAP
    }

    fn parts(&self) -> impl Iterator<Item = &Part> {
        self.glyph.iter().chain(&self.text)
    }

    fn width(&self) -> i32 {
        self.parts().map(|p| p.width).sum::<i32>() + self.gap()
    }

    fn height(&self) -> i32 {
        self.parts().map(|p| p.height).max().unwrap_or(0)
    }
}

struct Painter<'a, 'b> {
    looks: Looks<'a>,
    scale: u32,
    fonts: &'b mut Text,
    scene: Scene,
}

impl Painter<'_, '_> {
    fn part(&mut self, text: &str, family: &str, size: f32) -> Part {
        let font = Font {
            family: family.to_owned(),
            size,
        };
        let metrics = self.fonts.line_metrics(&font);
        Part {
            text: text.to_owned(),
            width: self.fonts.advance(text, &font, self.scale),
            height: metrics.height,
            ascent: metrics.ascent,
            font,
        }
    }

    fn color(&self, class: Option<&str>) -> Color {
        let menu = self.looks.menu;
        class
            .and_then(|class| self.looks.states.get(class))
            .map_or(menu.color, |color| *color)
    }

    fn shape(&mut self, cell: &Cell) -> Shaped {
        let looks = self.looks;
        let base = looks.menu.font.size;
        let (text_size, glyph_size) = if cell.large {
            (base * LARGE, base * LARGE_GLYPH)
        } else if cell.text.is_empty() {
            (base, base * GLYPH)
        } else {
            (base, base * INLINE_GLYPH)
        };
        Shaped {
            glyph: cell
                .glyph
                .as_deref()
                .map(|g| self.part(g, looks.glyph_family, glyph_size)),
            text: (!cell.text.is_empty())
                .then(|| self.part(&cell.text, &looks.menu.font.family, text_size)),
            color: self.color(cell.class.as_deref()),
            place: cell.place,
        }
    }

    /// Cuts the text of `cell` so that the cell is at most `width` wide.
    fn fit(&mut self, cell: &mut Shaped, width: i32) {
        if cell.width() <= width {
            return;
        }
        let room = width - cell.glyph.as_ref().map_or(0, |g| g.width) - cell.gap();
        if let Some(part) = &mut cell.text {
            part.text = cut(self.fonts, &part.text, &part.font, self.scale, room);
            part.width = self.fonts.advance(&part.text, &part.font, self.scale);
        }
    }

    fn draw(&mut self, cell: Shaped, rect: Rect) {
        let free = (rect.width - cell.width()).max(0);
        let mut x = rect.x
            + match cell.place {
                Place::Left => 0,
                Place::Center => free / 2,
                Place::Right => free,
            };
        let (color, gap) = (cell.color, cell.gap());
        for part in cell.glyph.into_iter().chain(cell.text) {
            // A glyph is not cut: what it pushes out of the column is left out.
            let width = part.width.min(rect.x + rect.width - x);
            if width <= 0 {
                break;
            }
            self.scene.push(Op::Text {
                rect: Rect { x, width, ..rect },
                baseline: (rect.height - part.height) / 2 + part.ascent,
                text: part.text,
                font: part.font,
                color,
                align: Align::Left,
            });
            x += part.width + gap;
        }
    }

    fn separator(&mut self, x: i32, y: i32, width: i32) {
        let color = self.looks.menu.disabled_color;
        self.scene.push(Op::Box {
            rect: Rect {
                x,
                y: y + SEPARATOR / 2,
                width,
                height: 1,
            },
            paint: crate::style::Paint {
                fill: color,
                border: color,
            },
            border_width: 0,
            radius: 0,
        });
    }
}

/// `text` cut to fit `width` logical pixels, with an ellipsis where it was cut.
pub(crate) fn cut(fonts: &mut Text, text: &str, font: &Font, scale: u32, width: i32) -> String {
    if fonts.advance(text, font, scale) <= width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut fits, mut over) = (0, chars.len());
    while over - fits > 1 {
        let middle = (fits + over) / 2;
        let cut: String = chars[..middle].iter().chain(&['…']).collect();
        if fonts.advance(&cut, font, scale) <= width {
            fits = middle;
        } else {
            over = middle;
        }
    }
    chars[..fits].iter().chain(&['…']).collect()
}

/// `text` in lines that fit `width`, broken at spaces and newlines.
fn wrap(fonts: &mut Text, text: &str, font: &Font, scale: u32, width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let joined = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || fonts.advance(&joined, font, scale) <= width {
                line = joined;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            }
        }
        lines.push(line);
    }
    lines
        .iter()
        .map(|line| cut(fonts, line, font, scale, width))
        .collect()
}

/// The widths of the columns of a block, of rows of more than one cell.
fn columns(block: &[Vec<Shaped>]) -> Vec<i32> {
    let mut columns = Vec::new();
    for row in block.iter().filter(|r| r.len() > 1) {
        columns.resize(columns.len().max(row.len()), 0);
        for (column, cell) in columns.iter_mut().zip(row) {
            *column = (*column).max(cell.width());
        }
    }
    columns
}

fn natural(block: &[Vec<Shaped>]) -> i32 {
    let columns = columns(block);
    let table = columns.iter().sum::<i32>() + COLUMN_GAP * (columns.len() as i32 - 1).max(0);
    let single = block.iter().filter(|r| r.len() == 1).map(|r| r[0].width());
    single.fold(table, i32::max)
}

/// The columns made to take `width`: the widest give way, or all share what is left.
fn spread(mut columns: Vec<i32>, width: i32) -> Vec<i32> {
    let count = columns.len() as i32;
    if count == 0 {
        return columns;
    }
    let room = (width - COLUMN_GAP * (count - 1)).max(0);
    let mut total: i32 = columns.iter().sum();
    while total > room {
        if let Some(widest) = columns.iter_mut().max() {
            *widest -= 1;
        }
        total -= 1;
    }
    let extra = room - total;
    for (i, column) in columns.iter_mut().enumerate() {
        *column += extra / count + i32::from((i as i32) < extra % count);
    }
    columns
}

/// Lays `panel` out for an output of `scale` 120ths, at most `room` high: rows that would not fit
/// are left out, and the footer stays.
pub fn view(looks: Looks<'_>, panel: &Panel, room: i32, scale: u32, fonts: &mut Text) -> View {
    let menu = looks.menu;
    let border = menu.background.map_or(0, |b| b.border_width as i32);
    let [x, y] = Background::popup_padding(menu.background, menu.padding, i32::MAX);
    let font = &menu.font;
    let metrics = fonts.line_metrics(font);
    let line = metrics.height + 2 * ROW_PADDING;
    let mut painter = Painter {
        looks,
        scale,
        fonts,
        scene: Vec::new(),
    };
    let blocks: Vec<Vec<Vec<Shaped>>> = panel
        .rows
        .split(|row| row.is_empty())
        .filter(|block| block.iter().flatten().any(|c| !c.is_empty()))
        .map(|block| {
            block
                .iter()
                .map(|row| row.iter().map(|c| painter.shape(c)).collect())
                .collect()
        })
        .collect();
    let title = painter.fonts.advance(&panel.title, font, scale);
    let footer = panel.footer.lines();
    let footer = footer
        .map(|line| painter.fonts.advance(line, font, scale))
        .max()
        .map_or(0, |wide| wide.min(FOOTER_WIDTH));
    let inner = blocks
        .iter()
        .map(|b| natural(b))
        .fold(title.max(footer).max(MIN_WIDTH), i32::max)
        .min(MAX_WIDTH);
    let left = border + x + INSET;
    let width = inner + 2 * left;
    let footer = wrap(painter.fonts, &panel.footer, font, scale, inner);
    let footer_height = if footer.is_empty() {
        0
    } else {
        SEPARATOR + footer.len() as i32 * line
    };
    // The rows may reach down to here.
    let limit = room - footer_height - y - border;

    // The background comes first; its height is set at the end.
    if let Some(background) = menu.background {
        painter.scene.push(Op::Box {
            rect: Rect::default(),
            paint: background.normal,
            border_width: background.border_width,
            radius: background.radius,
        });
    }
    let whole = |top: i32, height: i32| Rect {
        x: left,
        y: top,
        width: inner,
        height,
    };
    let mut top = border + y;
    let centred = |painter: &mut Painter<'_, '_>, text: &str, color: Color, rect: Rect| {
        painter.scene.push(Op::Text {
            rect,
            text: cut(painter.fonts, text, font, scale, rect.width),
            font: font.clone(),
            color,
            align: Align::Center,
            baseline: (rect.height - metrics.height) / 2 + metrics.ascent,
        });
    };
    let mut drawn = false;
    if !panel.title.is_empty() {
        centred(&mut painter, &panel.title, menu.color, whole(top, line));
        top += line;
        drawn = true;
    }
    'blocks: for (n, block) in blocks.into_iter().enumerate() {
        let widths = spread(columns(&block), inner);
        for (i, mut row) in block.into_iter().enumerate() {
            let content = row.iter().map(Shaped::height).max().unwrap_or(0);
            let height = content.max(metrics.height) + 2 * ROW_PADDING;
            // A line before each block but what comes first; after a title, too.
            let parted = i == 0 && (n > 0 || drawn);
            let above = if parted { SEPARATOR } else { 0 };
            if top + above + height > limit {
                break 'blocks;
            }
            if parted {
                painter.separator(border + x, top, width - 2 * (border + x));
                top += SEPARATOR;
            }
            if row.len() == 1 {
                if let Some(mut cell) = row.pop() {
                    painter.fit(&mut cell, inner);
                    painter.draw(cell, whole(top, height));
                }
            } else {
                let mut column = left;
                for (mut cell, &wide) in row.into_iter().zip(&widths) {
                    painter.fit(&mut cell, wide);
                    let rect = Rect {
                        x: column,
                        width: wide,
                        ..whole(top, height)
                    };
                    painter.draw(cell, rect);
                    column += wide + COLUMN_GAP;
                }
            }
            top += height;
            drawn = true;
        }
    }
    if !footer.is_empty() {
        if drawn {
            painter.separator(border + x, top, width - 2 * (border + x));
            top += SEPARATOR;
        }
        let color = painter.color(Some(DIMMED));
        for text in &footer {
            centred(&mut painter, text, color, whole(top, line));
            top += line;
        }
    }
    let height = top + y + border;
    let mut scene = painter.scene;
    if menu.background.is_some()
        && let Some(Op::Box { rect, .. }) = scene.first_mut()
    {
        *rect = Rect {
            x: 0,
            y: 0,
            width,
            height,
        };
    }
    View {
        scene,
        size: (width, height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::paint::UNSCALED;

    fn of(json: &str, room: i32) -> View {
        let config = Config::parse("[script.a]\nexec = \"c\"").unwrap();
        let looks = Looks {
            menu: &config.menu,
            states: &config.scripts["a"].states,
            glyph_family: "monospace",
        };
        let panel = Panel::parse(&serde_json::from_str(json).unwrap()).unwrap();
        view(looks, &panel, room, UNSCALED, &mut Text::default())
    }

    fn texts(view: &View) -> Vec<(String, Rect, Color)> {
        let text = |op: &Op| match op {
            Op::Text {
                text, rect, color, ..
            } => Some((text.clone(), *rect, *color)),
            _ => None,
        };
        view.scene.iter().filter_map(text).collect()
    }

    fn find(view: &View, wanted: &str) -> (Rect, Color) {
        let all = texts(view);
        let found = all.iter().find(|t| t.0 == wanted);
        let found = found.unwrap_or_else(|| panic!("no {wanted} in {all:?}"));
        (found.1, found.2)
    }

    #[test]
    fn a_block_has_columns_of_its_own() {
        let view = of(
            r#"{"rows":[["a","bbbbbbbb"],["cccc","d"],[],["e",{"text":"f","align":"right"}]]}"#,
            800,
        );
        let [a, b, c, d, e, f] = ["a", "bbbbbbbb", "cccc", "d", "e", "f"].map(|t| find(&view, t).0);
        assert_eq!((a.x, b.x), (c.x, d.x));
        assert_eq!(a.y, b.y);
        assert!(e.y > c.y + c.height);
        assert_eq!(e.x, a.x);
        // To the right edge of the panel, as wide as the content at its least.
        assert_eq!(f.x + f.width, a.x + MIN_WIDTH);
        assert!(view.size.0 > MIN_WIDTH);
    }

    #[test]
    fn a_row_of_one_cell_spans_the_panel() {
        let view = of(
            r#"{"rows":[[{"text":"now","align":"center"}],["a","b"]]}"#,
            800,
        );
        let (now, a) = (find(&view, "now").0, find(&view, "a").0);
        assert!(now.x > a.x + 20, "{now:?} {a:?}");
    }

    #[test]
    fn colours_are_those_of_the_states() {
        let view = of(
            r#"{"title":"t","rows":[[{"text":"w","class":"warning"},{"text":"d","class":"dimmed"},
                {"text":"o","class":"odd"}]],"footer":"f"}"#,
            800,
        );
        let config = Config::parse("[script.a]\nexec = \"c\"").unwrap();
        let states = &config.scripts["a"].states;
        assert_eq!(find(&view, "w").1, states["warning"]);
        assert_eq!(find(&view, "d").1, config.scripts["a"].states["dimmed"]);
        assert_eq!(find(&view, "o").1, config.menu.color);
        assert_eq!(find(&view, "f").1, config.scripts["a"].states["dimmed"]);
        assert_eq!(find(&view, "t").1, config.menu.color);
    }

    #[test]
    fn what_is_too_wide_is_cut() {
        let long = "w".repeat(64);
        let view = of(
            &format!(
                r#"{{"title":"{long}","rows":[["{long}","{long}","{long}"],["{long}"]],
                    "footer":"{long} {long} {long}"}}"#
            ),
            800,
        );
        assert!(view.size.0 <= MAX_WIDTH + 2 * 20);
        for (text, rect, _) in texts(&view) {
            assert!(text.ends_with('…'), "{text}");
            assert!(
                rect.x >= 0 && rect.x + rect.width <= view.size.0,
                "{rect:?}"
            );
        }
        // Eight columns of nothing but glyphs still end inside.
        let glyphs = [r#"{"glyph":"wwwwwwww","text":"x"}"#; 8].join(",");
        let view = of(&format!(r#"{{"rows":[[{glyphs}]]}}"#), 800);
        for (_, rect, _) in texts(&view) {
            assert!(rect.width >= 0 && rect.x + rect.width <= view.size.0);
        }
    }

    #[test]
    fn rows_that_do_not_fit_are_left_out_and_the_footer_stays() {
        let rows: Vec<String> = (0..30).map(|i| format!(r#"["row{i}"]"#)).collect();
        let json = format!(r#"{{"rows":[{}],"footer":"source"}}"#, rows.join(","));
        let view = of(&json, 200);
        assert!(view.size.1 <= 200, "{:?}", view.size);
        find(&view, "row0");
        find(&view, "source");
        assert!(!texts(&view).iter().any(|t| t.0 == "row29"));
        assert!(of(&json, 2000).size.1 > view.size.1);
    }
}
