//! Places the panel items along the bar, from top to bottom, and asks each to draw itself.
//! Every item registers what can be clicked, so that modules share hover and click handling.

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

    // `None` fills what the others leave.
    let lengths: Vec<Option<i32>> = panel
        .items
        .iter()
        .map(|item| match item {
            Item::Taskbar => None,
            Item::Clock => Some(clock_length(config, content)),
        })
        .collect();
    let gaps = panel.spacing as i32 * (lengths.len() as i32 - 1).max(0);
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
            Item::Clock => {
                let id = ItemId { module, index: 0 };
                draw_clock(&mut scene, config, content, rect, state(id));
                targets.push(Target { id, rect });
            }
        }
        top += length + panel.spacing as i32;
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
                module: 1,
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
                Op::Box { .. } => panic!("a box"),
            })
            .collect();
        assert_eq!(lines, [(2, 772, 38, 9), (2, 783, 38, 12)]);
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
            clock: &[],
            clock_metrics: &[],
        };
        layout(&Config::default(), &content, (1, 1), |_| State::Normal);
    }
}
