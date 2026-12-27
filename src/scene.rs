//! What a bar shows, in logical pixels. Two equal scenes look the same, so that a bar is only
//! drawn again when its scene changes.

use std::rc::Rc;

use crate::asb::Asb;
use crate::config::Font;
use crate::style::{Color, Paint};
use crate::symbols::Symbol;
use crate::tray::Image;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= f64::from(self.x)
            && y >= f64::from(self.y)
            && x < f64::from(self.x) + f64::from(self.width)
            && y < f64::from(self.y) + f64::from(self.height)
    }

    /// Shrunk by `x` on the left and right and by `y` at the top and bottom.
    pub fn inset(&self, x: i32, y: i32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            width: (self.width - 2 * x).max(0),
            height: (self.height - 2 * y).max(0),
        }
    }
}

/// Where a line goes along the width of its rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

/// Where the pixels of an [`Op::Image`] come from.
#[derive(Clone, Debug, PartialEq)]
pub enum Picture {
    /// An icon by theme name or path. `revision` tells the versions of a file apart.
    Named {
        name: Rc<str>,
        revision: u64,
    },
    Pixels(Rc<Image>),
    /// A PNG file in memory.
    Png(Rc<Vec<u8>>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// A filled rectangle with a border inside its edges.
    Box {
        rect: Rect,
        paint: Paint,
        border_width: u32,
        /// Of its corners; 0 for square ones.
        radius: u32,
    },
    /// An icon filling `rect`, by theme name or path, with two adjustments.
    Icon {
        rect: Rect,
        name: Rc<str>,
        adjust: [Asb; 2],
        /// Of a symbolic icon.
        color: Color,
    },
    /// An icon that an application gives, filling `rect`.
    Image {
        rect: Rect,
        picture: Picture,
        adjust: [Asb; 2],
        /// Of a symbolic icon.
        color: Color,
    },
    /// A symbol of the bar's own, in the middle of `rect`.
    Symbol {
        rect: Rect,
        symbol: Symbol,
        color: Color,
    },
    /// Carets under a part of a line of text: as many `^` of `font` as fit best, spread from
    /// `from` to `to`, which are physical pixels from the left of `rect`, so that they are
    /// under what they mean at every scale.
    Carets {
        rect: Rect,
        from: i32,
        to: i32,
        font: Font,
        color: Color,
        /// From the top of `rect` to the baseline.
        baseline: i32,
    },
    /// One line of text in `rect`, clipped to it.
    Text {
        rect: Rect,
        text: String,
        font: Font,
        color: Color,
        align: Align,
        /// From the top of `rect` to the baseline.
        baseline: i32,
    },
}

impl Op {
    /// Where it is drawn.
    pub fn rect(&self) -> Rect {
        match self {
            Self::Box { rect, .. }
            | Self::Icon { rect, .. }
            | Self::Image { rect, .. }
            | Self::Symbol { rect, .. }
            | Self::Carets { rect, .. }
            | Self::Text { rect, .. } => *rect,
        }
    }
}

pub type Scene = Vec<Op>;
