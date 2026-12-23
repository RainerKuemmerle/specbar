//! Places the panel items along the bar, from top to bottom, and asks each to draw itself.
//! Every item registers what can be clicked, so that modules share hover and click handling.

use std::rc::Rc;

use crate::asb::Asb;
use crate::config::{Config, Item};
use crate::scene::{Op, Rect, Scene};
use crate::style::{Background, State};
use crate::text::LineMetrics;

/// Something clickable: the panel item at index `module`, and a part of it chosen by that item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemId {
    pub module: usize,
    pub index: usize,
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

/// What the modules show and how their text measures.
pub struct Content<'a> {
    /// The icon of each launcher entry; empty for one without.
    pub launcher: &'a [Rc<str>],
    /// The clock's lines, formatted.
    pub clock: &'a [String],
    pub clock_metrics: &'a [LineMetrics],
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
    // `None` fills what the others leave.
    let lengths: Vec<Option<i32>> = panel
        .items
        .iter()
        .map(|item| match item {
            Item::Taskbar => None,
            Item::Clock => Some(clock_length(config, content)),
            Item::Launcher => Some(launcher.length),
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
        match item {
            Item::Taskbar => {}
            Item::Launcher => {
                draw_launcher(&mut scene, config, content, &launcher, rect, |index| {
                    state(ItemId { module, index })
                });
                targets.extend((0..content.launcher.len()).map(|index| {
                    let mut hit = launcher.cell(index, rect);
                    // With one column, the whole width of the bar, as in tint2.
                    if launcher.columns == 1 {
                        (hit.x, hit.width) = (bounds.x, bounds.width);
                    }
                    Target {
                        id: ItemId { module, index },
                        rect: hit,
                    }
                }));
            }
            Item::Clock => {
                let id = ItemId { module, index: 0 };
                draw_clock(&mut scene, config, content, rect, state(id));
                targets.push(Target { id, rect });
            }
        }
        if length > 0 {
            top += length + panel.spacing as i32;
        }
    }
    (scene, targets)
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
    fn launcher(config: &Config, count: usize, width: i32) -> Self {
        let launcher = &config.launcher;
        let border = border_of(launcher.background);
        let [x, y] = launcher.padding.map(|p| p as i32);
        let spacing = launcher.spacing as i32;
        let inner = width - 2 * (border + x);
        let size = inner.min(launcher.icon_size as i32).max(0);
        let columns = ((inner + spacing) / (size + spacing).max(1)).max(1);
        // What is left over is split, the smaller half on the left.
        let margin = (inner - (columns - 1) * (size + spacing) - size).max(0);
        let rows = i32::try_from(count)
            .unwrap_or(i32::MAX)
            .saturating_add(columns - 1)
            / columns;
        let length = if rows == 0 || size == 0 {
            0
        } else {
            rows.saturating_mul(size + spacing)
                .saturating_add(2 * (border + y) - spacing)
        };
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

fn draw_launcher(
    scene: &mut Scene,
    config: &Config,
    content: &Content<'_>,
    grid: &Grid,
    rect: Rect,
    state: impl Fn(usize) -> State,
) {
    if grid.length == 0 {
        return;
    }
    push_box(scene, config.launcher.background, rect, State::Normal);
    for (index, name) in content.launcher.iter().enumerate() {
        let cell = grid.cell(index, rect);
        let state = state(index);
        push_box(scene, config.launcher.icon_background, cell, state);
        let effect = match state {
            State::Normal => Asb::IDENTITY,
            State::Hover => config.panel.hover_icon_asb,
            State::Pressed => config.panel.pressed_icon_asb,
        };
        scene.push(Op::Icon {
            rect: cell,
            name: Rc::clone(name),
            adjust: [config.launcher.icon_asb, effect],
        });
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

    fn build(config: &Config, state: State) -> (Scene, Vec<Target>) {
        let content = Content {
            launcher: &[],
            clock: &["23 Dec".to_owned(), "18:42".to_owned()],
            clock_metrics: &METRICS,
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
                module: 2,
                index: 0
            }
        );
        // nothing but the clock: the rest stays transparent
        assert_eq!(scene.len(), 3);
        assert!(matches!(&scene[0], Op::Box { rect: r, .. } if *r == rect(770, 30)));
        let lines: Vec<_> = scene[1..]
            .iter()
            .map(|op| match op {
                Op::Text { rect, baseline, .. } => (rect.x, rect.y, rect.width, *baseline),
                _ => panic!("not text"),
            })
            .collect();
        assert_eq!(lines, [(2, 772, 38, 9), (2, 783, 38, 12)]);
    }

    fn build_launcher(config: &Config, icons: usize, hovered: usize) -> (Scene, Vec<Target>) {
        let names: Vec<Rc<str>> = (0..icons).map(|i| i.to_string().into()).collect();
        let content = Content {
            launcher: &names,
            clock: &[],
            clock_metrics: &[],
        };
        layout(config, &content, (config.panel.width as i32, 800), |id| {
            if id.index == hovered {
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
        assert_eq!(target_at(&targets, 0.0, 31.0).map(|id| id.index), Some(1));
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
    fn an_empty_launcher_takes_no_room() {
        let mut config = Config::default();
        config.panel.items = vec![Item::Launcher, Item::Clock];
        let content = Content {
            launcher: &[],
            clock: &[],
            clock_metrics: &[],
        };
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
        let content = Content {
            launcher: &[],
            clock: &[],
            clock_metrics: &[],
        };
        layout(&Config::default(), &content, (1, 1), |_| State::Normal);
    }
}
