//! Round corners, in physical pixels: how much of each pixel of a corner lies inside the curves,
//! how a border and a fill are blended there, and how what lies in a box is kept inside it.
//! See `specs/042-rounded-corners/research.md`.

use std::rc::Rc;

use tiny_skia::Pixmap;

use crate::scene::Rect;

/// The top left corner of a box; the other three mirror it.
struct Corner {
    radius: i32,
    border: i32,
    /// By row: how much of each pixel is inside the box, and how much inside its border.
    coverage: Vec<(u8, u8)>,
}

impl Corner {
    fn new(radius: i32, border: i32) -> Self {
        let outer = radius as f32;
        // Around the same centre. A border as wide as the radius leaves the inside square.
        let inner = (radius - border) as f32;
        let part = |edge: f32, distance: f32| {
            ((edge + 0.5 - distance).clamp(0.0, 1.0) * 255.0).round() as u8
        };
        let coverage = (0..radius)
            .flat_map(|row| (0..radius).map(move |column| (column, row)))
            .map(|(column, row)| {
                let distance = (outer - column as f32 - 0.5).hypot(outer - row as f32 - 0.5);
                let inside = match inner > 0.0 {
                    true => part(inner, distance),
                    false => 0,
                };
                (part(outer, distance), inside)
            })
            .collect();
        Self {
            radius,
            border,
            coverage,
        }
    }

    /// Whether `content` reaches into one of the four corners of `rect`.
    fn touched(&self, rect: Rect, content: Rect) -> bool {
        let radius = self.radius;
        let across =
            content.x < rect.x + radius || content.x + content.width > rect.x + rect.width - radius;
        let down = content.y < rect.y + radius
            || content.y + content.height > rect.y + rect.height - radius;
        across && down
    }

    /// The pixels of the four corners of `rect` that are in an image of `width` and `height`:
    /// where their four bytes start, and their coverage.
    fn pixels(
        &self,
        rect: Rect,
        (width, height): (i32, i32),
    ) -> impl Iterator<Item = (usize, (u8, u8))> {
        let radius = self.radius;
        let (right, bottom) = (rect.x + rect.width - 1, rect.y + rect.height - 1);
        (0..4).flat_map(move |corner| {
            (0..radius).flat_map(move |row| {
                (0..radius).filter_map(move |column| {
                    let x = match corner & 1 {
                        0 => rect.x + column,
                        _ => right - column,
                    };
                    let y = match corner & 2 {
                        0 => rect.y + row,
                        _ => bottom - row,
                    };
                    let inside = x >= 0 && y >= 0 && x < width && y < height;
                    inside.then(|| {
                        let coverage = self.coverage[(row * radius + column) as usize];
                        ((y * width + x) as usize * 4, coverage)
                    })
                })
            })
        })
    }
}

/// A box with round corners whose content is being drawn.
struct Open {
    rect: Rect,
    corner: Rc<Corner>,
    /// The pixels of its corners as the box itself left them, once something is drawn over one:
    /// what lies in the middle of a box cannot stick out, and most does.
    under: Option<Vec<[u8; 4]>>,
    /// The background of the whole surface: everything is its content.
    surface: bool,
}

/// What the rounded boxes of one picture share.
#[derive(Default)]
pub struct Corners {
    /// By radius and border: the cells of a bar or a calendar are alike.
    known: Vec<Rc<Corner>>,
    /// The boxes being filled, each in the one before it.
    open: Vec<Open>,
}

fn size(pixmap: &Pixmap) -> (i32, i32) {
    (pixmap.width() as i32, pixmap.height() as i32)
}

fn at(pixmap: &mut Pixmap, start: usize) -> &mut [u8; 4] {
    // The offsets are those of pixels of the image.
    &mut pixmap.data_mut().as_chunks_mut::<4>().0[start / 4]
}

/// `a` over 255 of one channel and the rest of the other, rounded.
fn mix(a: u8, of_a: u8, b: u8, of_b: u8) -> u8 {
    let sum = u32::from(a) * u32::from(of_a) + u32::from(b) * u32::from(of_b);
    ((sum + 127) / 255).min(255) as u8
}

impl Corners {
    pub fn any_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// Blends the corners of a box, `radius` wide and high and not more than half of `rect`, with
    /// the premultiplied colours `fill` and `border`. Every pixel is blended once, so that a
    /// see-through border meets a see-through fill without a seam.
    pub fn draw(
        &mut self,
        pixmap: &mut Pixmap,
        rect: Rect,
        (radius, border): (i32, i32),
        (fill, line): ([u8; 4], [u8; 4]),
    ) {
        let corner = self.corner(radius, border);
        for (start, (outer, inner)) in corner.pixels(rect, size(pixmap)) {
            if outer == 0 {
                continue;
            }
            let source: [u8; 4] =
                std::array::from_fn(|i| mix(fill[i], inner, line[i], outer.saturating_sub(inner)));
            let pixel = at(pixmap, start);
            *pixel = std::array::from_fn(|i| {
                let kept = mix(pixel[i], 255 - source[3], 0, 0);
                source[i].saturating_add(kept)
            });
        }
    }

    /// Takes what is drawn from now on within `rect` to be its content, to be kept inside the
    /// curve. The box itself is drawn already.
    pub fn keep_in(&mut self, rect: Rect, (radius, border): (i32, i32), surface: bool) {
        let corner = self.corner(radius, border);
        self.open.push(Open {
            rect,
            corner,
            under: None,
            surface,
        });
    }

    /// Closes the boxes that what comes next, in `rect`, does not lie in. What is on exactly the
    /// rectangle of a box is on it, not in it: an icon on its own cell keeps its corners.
    pub fn next(&mut self, pixmap: &mut Pixmap, rect: Rect) {
        while let Some(top) = self.open.last_mut() {
            let holds = rect != top.rect
                && rect.x >= top.rect.x
                && rect.y >= top.rect.y
                && rect.x + rect.width <= top.rect.x + top.rect.width
                && rect.y + rect.height <= top.rect.y + top.rect.height;
            if holds || top.surface {
                // What lies in a box inside this one lies in this one's corners only if that
                // box does, so only the box on top has to be looked at.
                if top.under.is_none() && top.corner.touched(top.rect, rect) {
                    let pixels = top.corner.pixels(top.rect, size(pixmap));
                    let under = pixels.map(|(start, _)| *at(pixmap, start));
                    top.under = Some(under.collect());
                }
                return;
            }
            self.close(pixmap);
        }
    }

    /// Closes every box.
    pub fn close_all(&mut self, pixmap: &mut Pixmap) {
        while !self.open.is_empty() {
            self.close(pixmap);
        }
    }

    /// Takes the corners back to what the box left there, as far as the inner curve does not
    /// cover them.
    fn close(&mut self, pixmap: &mut Pixmap) {
        let Some(open) = self.open.pop() else {
            return;
        };
        let Some(under) = open.under else {
            return;
        };
        let pixels = open.corner.pixels(open.rect, size(pixmap));
        for ((start, (_, inner)), under) in pixels.zip(under) {
            let pixel = at(pixmap, start);
            *pixel = std::array::from_fn(|i| mix(pixel[i], inner, under[i], 255 - inner));
        }
    }

    fn corner(&mut self, radius: i32, border: i32) -> Rc<Corner> {
        let found = self
            .known
            .iter()
            .find(|c| (c.radius, c.border) == (radius, border));
        if let Some(found) = found {
            return Rc::clone(found);
        }
        let corner = Rc::new(Corner::new(radius, border));
        self.known.push(Rc::clone(&corner));
        corner
    }
}
