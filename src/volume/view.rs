//! What the volume panel looks like, apart from Wayland: its size, the scene, what is where and
//! which value a place on a slider means. Devices are named by their index, never by their row.

use super::{Device, Kind};
use crate::config::{self, Font};
use crate::i18n::{Key, Words};
use crate::layout::Mark;
use crate::scene::{Align, Op, Rect, Scene};
use crate::style::{Background, Color, Paint, State};
use crate::text::{LineMetrics, Text};

/// Of the whole panel, in logical pixels, for a font of usual size.
const WIDTH: i32 = 300;
const MAX_WIDTH: i32 = 480;
/// Around a row's text, above and below.
const ROW_PADDING: i32 = 3;
/// The column of the mark of the default device.
const COLUMN: i32 = 22;
const SEPARATOR: i32 = 9;
/// Between the parts of the slider's row.
const GAP: i32 = 8;
const TRACK: i32 = 4;
const KNOB: i32 = 12;
/// Devices of one list that are shown at once, at most and at least.
pub const MAX_ROWS: usize = 8;
const MIN_ROWS: usize = 2;

/// What is under the pointer, or what the keyboard is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// The mute button of the default device, by its index.
    Mute(Kind, u32),
    Slider(Kind, u32),
    Device(Kind, u32),
    /// Scrolls a list that is too long: down if `true`.
    More(Kind, bool),
    Mixer,
}

/// The tables of the configuration that say how it looks.
#[derive(Clone, Copy)]
pub struct Looks<'a> {
    pub words: &'a Words,
    pub menu: &'a config::Menu,
    pub volume: &'a config::Volume,
    pub microphone: &'a config::Microphone,
}

/// One section: the outputs or the inputs.
pub struct Section<'a> {
    pub devices: &'a [Device],
    pub default: Option<&'a Device>,
    /// What the mute button shows.
    pub mark: Mark,
}

/// What a panel shows at one time.
pub struct Page<'a> {
    pub sections: [Option<Section<'a>>; 2],
    /// The entry that opens the full mixer.
    pub mixer: bool,
    /// The first device shown of each list.
    pub first: [usize; 2],
    /// How many devices of a list are shown at once.
    pub rows: usize,
    pub hover: Option<Hit>,
    pub focus: Option<Hit>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub scene: Scene,
    pub size: (i32, i32),
    /// What can be clicked.
    pub hits: Vec<(Rect, Hit)>,
    /// The line of each slider, with the device's index.
    pub sliders: [Option<(u32, Rect)>; 2],
    /// What the keyboard can be on, from the top, also what is scrolled away.
    pub order: Vec<Hit>,
    /// As [`Page::first`], but no further than there is something to show.
    pub first: [usize; 2],
}

impl View {
    pub fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        let found = self.hits.iter().find(|(rect, _)| rect.contains(x, y));
        found.map(|(_, hit)| *hit)
    }

    /// The device of this kind's slider and the percentage that `x` on it means.
    pub fn value(&self, kind: Kind, x: f64, max: u32) -> Option<(u32, u32)> {
        let (index, track) = self.sliders[kind as usize]?;
        // The knob's centre travels the track less half a knob at each end.
        let from = f64::from(track.x + KNOB / 2);
        let length = f64::from((track.width - KNOB).max(1));
        // A cast of a float saturates, and NaN becomes 0.
        let value = ((x - from) / length * f64::from(max)).round();
        Some((index, value.clamp(0.0, f64::from(max)) as u32))
    }
}

fn row_height(metrics: LineMetrics) -> i32 {
    metrics.height.max(16) + 2 * ROW_PADDING
}

/// How many devices each of `lists` lists may show, so that the panel is at most `room` high.
pub fn rows_for(looks: Looks<'_>, metrics: LineMetrics, lists: usize, room: i32) -> usize {
    let row = row_height(metrics);
    let menu = looks.menu;
    let border = menu.background.map_or(0, |b| b.border_width as i32);
    let [_, y] = Background::popup_padding(menu.background, menu.padding, i32::MAX);
    let edges = 2 * (border + y);
    // Each list has a title, a slider row, two rows of arrows and a line; then the mixer.
    let fixed = edges + lists as i32 * (4 * row + 4 + SEPARATOR) + row;
    let free = (room - fixed) / (row * lists.max(1) as i32);
    usize::try_from(free).unwrap_or(0).clamp(MIN_ROWS, MAX_ROWS)
}

/// `text` cut to fit `width` logical pixels, with an ellipsis where it was cut.
fn fit(fonts: &mut Text, text: &str, font: &Font, scale: u32, width: i32) -> String {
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

/// A name from the server, made fit to show.
fn name(description: &str, unnamed: &str) -> String {
    let clean = crate::tooltip::prepare(description).map(|(text, _)| text);
    crate::tooltip::one_line(&clean.unwrap_or_else(|| unnamed.to_owned()), 80)
}

struct Painter<'a, 'b> {
    looks: Looks<'a>,
    metrics: LineMetrics,
    scale: u32,
    fonts: &'b mut Text,
    view: View,
}

impl Painter<'_, '_> {
    fn text(&mut self, rect: Rect, text: &str, color: Color, align: Align) {
        let menu = self.looks.menu;
        let metrics = self.metrics;
        self.view.scene.push(Op::Text {
            rect,
            text: text.to_owned(),
            font: menu.font.clone(),
            color,
            align,
            baseline: (rect.height - metrics.height) / 2 + metrics.ascent,
        });
    }

    fn fill(&mut self, rect: Rect, color: Color) {
        self.view.scene.push(Op::Box {
            rect,
            paint: Paint {
                fill: color,
                border: color,
            },
            border_width: 0,
            radius: 0,
        });
    }

    fn highlight(&mut self, rect: Rect, on: bool) {
        if on && let Some(background) = self.looks.menu.item_background {
            self.view.scene.push(Op::Box {
                rect,
                paint: background.paint(State::Hover),
                border_width: background.border_width,
                radius: background.radius,
            });
        }
    }

    /// The mute button, the slider and the number.
    fn slider(&mut self, row: Rect, kind: Kind, section: &Section<'_>, page: &Page<'_>) {
        let Some(device) = section.default else {
            let color = self.looks.menu.disabled_color;
            let words = self.looks.words;
            self.text(row, words.text(Key::VolumeNoDevice), color, Align::Center);
            return;
        };
        let looks = self.looks;
        let index = device.index;
        let (mute, slider) = (Hit::Mute(kind, index), Hit::Slider(kind, index));
        self.view.order.extend([mute, slider]);
        let button = Rect {
            width: row.height,
            ..row
        };
        self.highlight(button, page.hover == Some(mute) || page.focus == Some(mute));
        self.view.hits.push((button, mute));
        let (font, points, color, muted_color) = match kind {
            Kind::Output => (
                &looks.volume.font,
                looks.volume.panel_points,
                looks.volume.color,
                looks.volume.muted_color,
            ),
            Kind::Input => (
                &looks.microphone.font,
                looks.microphone.panel_points,
                looks.menu.color,
                looks.microphone.muted_color,
            ),
        };
        let color = if device.muted { muted_color } else { color };
        match &section.mark {
            Mark::Glyph(glyph) => {
                let font = Font {
                    family: font.family.clone(),
                    size: points,
                };
                let metrics = self.fonts.line_metrics(&font);
                self.view.scene.push(Op::Text {
                    rect: button,
                    text: glyph.clone(),
                    color,
                    align: Align::Center,
                    baseline: (button.height - metrics.height) / 2 + metrics.ascent,
                    font,
                });
            }
            Mark::Symbol(symbol) => self.view.scene.push(Op::Symbol {
                rect: button.inset(3, 3),
                symbol: *symbol,
                color,
            }),
        }
        let percent = |n: u32| {
            looks
                .words
                .fill(Key::VolumePercent, &[("percent", &n.to_string())])
        };
        let widest = self
            .fonts
            .advance(&percent(150), &looks.menu.font, self.scale)
            .max(1);
        let number = Rect {
            x: row.x + row.width - widest,
            width: widest,
            ..row
        };
        let track = Rect {
            x: button.x + button.width + GAP,
            width: (number.x - GAP - (button.x + button.width + GAP)).max(KNOB),
            ..row
        };
        self.highlight(
            Rect {
                x: track.x - GAP / 2,
                width: track.width + GAP,
                ..track
            },
            page.focus == Some(slider),
        );
        self.view.hits.push((track, slider));
        self.view.sliders[kind as usize] = Some((index, track));
        let max = looks.volume.max.max(1);
        let travel = (track.width - KNOB).max(0);
        let at = (i64::from(travel) * i64::from(device.percent().min(max)) / i64::from(max)) as i32;
        let line = Rect {
            x: track.x + KNOB / 2,
            y: track.y + (track.height - TRACK) / 2,
            width: travel,
            height: TRACK,
        };
        self.fill(line, looks.volume.track_color);
        let filled = if device.muted {
            looks.menu.disabled_color
        } else {
            looks.volume.slider_color
        };
        self.fill(Rect { width: at, ..line }, filled);
        self.fill(
            Rect {
                x: track.x + at,
                y: track.y + (track.height - KNOB) / 2,
                width: KNOB,
                height: KNOB,
            },
            filled,
        );
        let percent = percent(device.percent());
        let color = if device.muted {
            looks.menu.disabled_color
        } else {
            looks.menu.color
        };
        self.text(number, &percent, color, Align::Right);
    }

    fn device(&mut self, row: Rect, kind: Kind, device: &Device, current: bool, page: &Page<'_>) {
        let hit = Hit::Device(kind, device.index);
        self.highlight(row, page.hover == Some(hit) || page.focus == Some(hit));
        self.view.hits.push((row, hit));
        let color = self.looks.menu.color;
        let mark = Rect {
            width: COLUMN,
            ..row
        };
        self.text(mark, if current { "●" } else { "○" }, color, Align::Center);
        let text = Rect {
            x: row.x + COLUMN + 2,
            width: (row.width - COLUMN - 4).max(0),
            ..row
        };
        let menu = self.looks.menu;
        let name = fit(
            self.fonts,
            &name(
                &device.description,
                self.looks.words.text(Key::UnnamedDevice),
            ),
            &menu.font,
            self.scale,
            text.width,
        );
        self.text(text, &name, color, Align::Left);
    }
}

/// Lays the panel out for an output of `scale` 120ths.
pub fn view(looks: Looks<'_>, page: &Page<'_>, scale: u32, fonts: &mut Text) -> View {
    let menu = looks.menu;
    let metrics = fonts.line_metrics(&menu.font);
    let row = row_height(metrics);
    let border = menu.background.map_or(0, |b| b.border_width as i32);
    let [x, y] = Background::popup_padding(menu.background, menu.padding, i32::MAX);
    let width = (metrics.height * 18).clamp(WIDTH, MAX_WIDTH);
    let inner = width - 2 * (border + x);
    let mut painter = Painter {
        looks,
        metrics,
        scale,
        fonts,
        view: View::default(),
    };
    let mut top = border + y;
    let line = |top: i32, height: i32| Rect {
        x: border + x,
        y: top,
        width: inner,
        height,
    };
    // The background is known to be first; its height is set at the end.
    let background = menu.background;
    if let Some(background) = background {
        painter.view.scene.push(Op::Box {
            rect: Rect::default(),
            paint: background.normal,
            border_width: background.border_width,
            radius: background.radius,
        });
    }
    let mut separate = false;
    for kind in Kind::ALL {
        let Some(section) = &page.sections[kind as usize] else {
            continue;
        };
        if std::mem::replace(&mut separate, true) {
            separator(&mut painter, line(top, SEPARATOR));
            top += SEPARATOR;
        }
        let title = looks
            .words
            .text([Key::VolumeOutput, Key::VolumeMicrophone][kind as usize]);
        let color = menu.disabled_color;
        painter.text(line(top, row), title, color, Align::Left);
        top += row;
        painter.slider(line(top, row + 4), kind, section, page);
        top += row + 4;

        let count = section.devices.len();
        let rows = page.rows.max(1);
        let first = page.first[kind as usize].min(count.saturating_sub(rows));
        painter.view.first[kind as usize] = first;
        let scrolls = count > rows;
        let current = section.default.map(|d| d.index);
        let arrow = |painter: &mut Painter<'_, '_>, down: bool, more: bool| {
            let rect = line(top, row);
            let hit = Hit::More(kind, down);
            painter.highlight(rect, more && page.hover == Some(hit));
            if more {
                painter.view.hits.push((rect, hit));
            }
            let color = if more {
                menu.color
            } else {
                menu.disabled_color
            };
            painter.text(rect, if down { "▼" } else { "▲" }, color, Align::Center);
        };
        if scrolls {
            arrow(&mut painter, false, first > 0);
            top += row;
        }
        for device in section.devices.iter().skip(first).take(rows) {
            let is_current = current == Some(device.index);
            painter.device(line(top, row), kind, device, is_current, page);
            top += row;
        }
        if scrolls {
            let rect = line(top, row);
            let more = first + rows < count;
            let hit = Hit::More(kind, true);
            painter.highlight(rect, more && page.hover == Some(hit));
            if more {
                painter.view.hits.push((rect, hit));
            }
            let color = if more {
                menu.color
            } else {
                menu.disabled_color
            };
            painter.text(rect, "▼", color, Align::Center);
            top += row;
        }
        let order = section.devices.iter().map(|d| Hit::Device(kind, d.index));
        painter.view.order.extend(order);
    }
    if page.mixer {
        if separate {
            separator(&mut painter, line(top, SEPARATOR));
            top += SEPARATOR;
        }
        let rect = line(top, row);
        let hit = Hit::Mixer;
        painter.highlight(rect, page.hover == Some(hit) || page.focus == Some(hit));
        painter.view.hits.push((rect, hit));
        painter.view.order.push(hit);
        let text = Rect {
            x: rect.x + 4,
            width: rect.width - 4,
            ..rect
        };
        let mixer = looks.words.text(Key::VolumeOpenMixer);
        painter.text(text, mixer, menu.color, Align::Left);
        top += row;
    }
    let height = top + y + border;
    let mut view = painter.view;
    view.size = (width, height);
    if background.is_some()
        && let Some(Op::Box { rect, .. }) = view.scene.first_mut()
    {
        *rect = Rect {
            x: 0,
            y: 0,
            width,
            height,
        };
    }
    view
}

fn separator(painter: &mut Painter<'_, '_>, rect: Rect) {
    let color = painter.looks.menu.disabled_color;
    painter.fill(
        Rect {
            y: rect.y + rect.height / 2,
            height: 1,
            ..rect
        },
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::paint::UNSCALED;
    use crate::volume::NORM;

    fn device(index: u32, percent: u32) -> Device {
        Device {
            index,
            name: index.to_string().into_bytes(),
            description: "A device with a name far longer than a panel is wide, ".repeat(3),
            volumes: vec![NORM / 100 * percent],
            muted: false,
            bluetooth: false,
            monitor: false,
        }
    }

    fn laid_out(outputs: &[Device], inputs: &[Device], first: usize, rows: usize) -> View {
        let config = Config::default();
        let words = Words::english();
        let looks = Looks {
            words: &words,
            menu: &config.menu,
            volume: &config.volume,
            microphone: &config.microphone_in_use,
        };
        let section = |devices| Section {
            devices,
            default: <[Device]>::first(devices),
            mark: Mark::Glyph("x".to_owned()),
        };
        let page = Page {
            sections: [
                Some(section(outputs)),
                (!inputs.is_empty()).then(|| section(inputs)),
            ],
            mixer: true,
            first: [first; 2],
            rows,
            hover: None,
            focus: None,
        };
        view(looks, &page, UNSCALED, &mut Text::default())
    }

    fn middle(view: &View, hit: Hit) -> Option<(f64, f64)> {
        let (rect, _) = view.hits.iter().find(|h| h.1 == hit)?;
        Some((
            f64::from(rect.x + rect.width / 2),
            f64::from(rect.y + rect.height / 2),
        ))
    }

    #[test]
    fn what_is_shown_is_hit_by_its_device() {
        let outputs = [device(3, 50), device(9, 10)];
        let view = laid_out(&outputs, &[device(4, 0)], 0, 8);
        for hit in [
            Hit::Mute(Kind::Output, 3),
            Hit::Slider(Kind::Output, 3),
            Hit::Device(Kind::Output, 3),
            Hit::Device(Kind::Output, 9),
            Hit::Mute(Kind::Input, 4),
            Hit::Slider(Kind::Input, 4),
            Hit::Device(Kind::Input, 4),
            Hit::Mixer,
        ] {
            let (x, y) = middle(&view, hit).expect("a place");
            assert_eq!(view.hit(x, y), Some(hit));
            assert!(view.order.contains(&hit), "{hit:?}");
        }
        // All inside, and nothing over anything else.
        for (n, (rect, _)) in view.hits.iter().enumerate() {
            assert!(rect.x >= 0 && rect.x + rect.width <= view.size.0);
            assert!(rect.y >= 0 && rect.y + rect.height <= view.size.1);
            for (other, _) in &view.hits[n + 1..] {
                let apart = rect.y + rect.height <= other.y
                    || other.y + other.height <= rect.y
                    || rect.x + rect.width <= other.x
                    || other.x + other.width <= rect.x;
                assert!(apart, "{rect:?} {other:?}");
            }
        }
        // Without a microphone there is no section of it.
        let view = laid_out(&outputs, &[], 0, 8);
        assert_eq!(view.sliders[Kind::Input as usize], None);
    }

    #[test]
    fn a_slider_means_nothing_to_the_maximum_from_end_to_end() {
        let view = laid_out(&[device(3, 50)], &[], 0, 8);
        let (_, track) = view.sliders[0].expect("a slider");
        let value = |x: i32| view.value(Kind::Output, f64::from(x), 150).map(|v| v.1);
        assert_eq!(value(-500), Some(0));
        assert_eq!(value(track.x + KNOB / 2), Some(0));
        assert_eq!(value(track.x + track.width - KNOB / 2), Some(150));
        assert_eq!(value(5000), Some(150));
        assert_eq!(value(track.x + track.width / 2), Some(75));
        assert_eq!(view.value(Kind::Input, 0.0, 100), None);
        assert_eq!(view.value(Kind::Output, f64::NAN, 100), Some((3, 0)));
    }

    #[test]
    fn a_long_list_shows_a_part_and_scrolls_no_further_than_its_end() {
        let outputs: Vec<_> = (0..20).map(|i| device(i, 1)).collect();
        let shown = |view: &View| {
            let devices = view.hits.iter().filter_map(|h| match h.1 {
                Hit::Device(_, index) => Some(index),
                _ => None,
            });
            devices.collect::<Vec<_>>()
        };
        let top = laid_out(&outputs, &[], 0, 4);
        assert_eq!(shown(&top), [0, 1, 2, 3]);
        assert!(middle(&top, Hit::More(Kind::Output, false)).is_none());
        assert!(middle(&top, Hit::More(Kind::Output, true)).is_some());
        let end = laid_out(&outputs, &[], 100, 4);
        assert_eq!(shown(&end), [16, 17, 18, 19]);
        assert_eq!(end.first[0], 16);
        assert!(middle(&end, Hit::More(Kind::Output, true)).is_none());
        // Scrolling changes nothing about the size.
        assert_eq!(top.size, end.size);
        assert_eq!(top.order.len(), 2 + 20 + 1);
    }

    #[test]
    fn the_rows_follow_the_room() {
        let config = Config::default();
        let words = Words::english();
        let looks = Looks {
            words: &words,
            menu: &config.menu,
            volume: &config.volume,
            microphone: &config.microphone_in_use,
        };
        let metrics = LineMetrics {
            ascent: 12,
            height: 16,
        };
        assert_eq!(rows_for(looks, metrics, 2, 0), MIN_ROWS);
        assert_eq!(rows_for(looks, metrics, 2, 100_000), MAX_ROWS);
        assert!(rows_for(looks, metrics, 2, 500) < rows_for(looks, metrics, 1, 500));
    }

    #[test]
    fn names_from_the_server_are_cleaned() {
        assert_eq!(name("a\nb\u{202e}c\u{7}", "Unnamed device"), "a bc");
        assert_eq!(name(" \n", "Unnamed device"), "Unnamed device");
        assert_eq!(name("", "Unnamed device"), "Unnamed device");
    }
}
