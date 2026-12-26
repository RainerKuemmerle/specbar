//! An `xdg_popup` beside an item of a bar, or beside a row of another popup: tooltips, which take
//! no input, and menus, the first of which grabs.

use wayland_client::protocol::{wl_compositor, wl_seat, wl_shm, wl_surface};
use wayland_client::{Proxy, QueueHandle};
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::shell::client::{
    xdg_popup::XdgPopup,
    xdg_positioner::{Anchor, ConstraintAdjustment, Gravity, XdgPositioner},
    xdg_surface::XdgSurface,
    xdg_wm_base::XdgWmBase,
};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;

use super::App;
use super::canvas::Canvas;
use crate::config::Edge;
use crate::icons::Icons;
use crate::scene::{Rect, Scene};
use crate::text::Text;

/// Where a popup goes: next to `anchor`, a rectangle of the parent, at this size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub anchor: Rect,
    pub size: (i32, i32),
    pub kind: Kind,
    /// Of the bar that it, or its menu, hangs on.
    pub edge: Edge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Centred on the anchor; the pointer goes through.
    Tooltip,
    /// Its start at the anchor's: its top beside a vertical bar, its left beside a horizontal one.
    Menu,
    /// As a menu, and to the other side of its parent if there is no room.
    Submenu,
}

/// What a popup hangs on.
pub enum Parent<'a> {
    Bar(&'a ZwlrLayerSurfaceV1),
    Popup(&'a Popup),
}

/// The anchor for a popup of `item` on a bar of the given size: the item across the whole bar,
/// so that the popup keeps clear of it.
pub fn beside(edge: Edge, (width, height): (i32, i32), item: Rect) -> Option<Rect> {
    if edge.horizontal() {
        let left = item.x.max(0);
        let right = item.x.saturating_add(item.width).min(width);
        return (height > 0 && right > left).then_some(Rect {
            x: left,
            y: 0,
            width: right - left,
            height,
        });
    }
    let top = item.y.max(0);
    let bottom = item.y.saturating_add(item.height).min(height);
    (width > 0 && bottom > top).then_some(Rect {
        x: 0,
        y: top,
        width,
        height: bottom - top,
    })
}

/// Which point of the anchor a popup hangs on, and which way it grows from there: away from the
/// bar's edge.
fn direction(kind: Kind, edge: Edge) -> (Anchor, Gravity) {
    match (kind, edge) {
        (Kind::Tooltip, Edge::Left) => (Anchor::Right, Gravity::Right),
        (Kind::Tooltip, Edge::Right) => (Anchor::Left, Gravity::Left),
        (Kind::Tooltip, Edge::Top) => (Anchor::Bottom, Gravity::Bottom),
        (Kind::Tooltip, Edge::Bottom) => (Anchor::Top, Gravity::Top),
        (Kind::Menu, Edge::Top) => (Anchor::BottomLeft, Gravity::BottomRight),
        (Kind::Menu, Edge::Bottom) => (Anchor::TopLeft, Gravity::TopRight),
        (Kind::Menu | Kind::Submenu, Edge::Right) => (Anchor::TopLeft, Gravity::BottomLeft),
        // Upwards, so that it does not reach over the bar.
        (Kind::Submenu, Edge::Bottom) => (Anchor::BottomRight, Gravity::TopRight),
        (Kind::Menu, Edge::Left) | (Kind::Submenu, Edge::Left | Edge::Top) => {
            (Anchor::TopRight, Gravity::BottomRight)
        }
    }
}

/// Away from the bar, and moved as needed to stay on the output.
fn positioner(wm_base: &XdgWmBase, place: Place, queue: &QueueHandle<App>) -> XdgPositioner {
    let positioner = wm_base.create_positioner(queue, ());
    let Rect {
        x,
        y,
        width,
        height,
    } = place.anchor;
    positioner.set_size(place.size.0, place.size.1);
    positioner.set_anchor_rect(x, y, width, height);
    let (anchor, gravity) = direction(place.kind, place.edge);
    positioner.set_anchor(anchor);
    positioner.set_gravity(gravity);
    let mut adjustment = ConstraintAdjustment::SlideX | ConstraintAdjustment::SlideY;
    if place.kind == Kind::Submenu {
        adjustment |= ConstraintAdjustment::FlipX;
    }
    positioner.set_constraint_adjustment(adjustment);
    positioner
}

/// What the compositor's side of a popup needs.
pub struct Globals<'a> {
    pub compositor: &'a wl_compositor::WlCompositor,
    pub wm_base: &'a XdgWmBase,
    pub viewporter: Option<&'a WpViewporter>,
}

pub struct Popup {
    /// Told apart from the popups before it, whose last events may still be queued.
    pub id: u32,
    canvas: Canvas,
    xdg: XdgSurface,
    popup: XdgPopup,
    pub place: Place,
    /// Where the compositor put it, from its parent's top left corner.
    pub at: (i32, i32),
    /// Acknowledged a configure event, so that it may be drawn.
    configured: bool,
    /// The grab that [`Self::start`] still has to ask for.
    held: Option<(wl_seat::WlSeat, u32)>,
    /// The sync that [`Self::start`] follows has been asked for.
    asked: bool,
    /// The token of a reposition that is not yet in effect.
    awaiting: Option<u32>,
    token: u32,
}

impl Popup {
    /// One that takes no grab is on its way at once. One that does waits for [`Self::start`].
    pub fn new(
        id: u32,
        place: Place,
        parent: &Parent<'_>,
        grab: Option<(&wl_seat::WlSeat, u32)>,
        globals: &Globals<'_>,
        queue: &QueueHandle<App>,
    ) -> Self {
        // Not a bar's surface, so no bar's id.
        let surface = globals.compositor.create_surface(queue, 0);
        if place.kind == Kind::Tooltip {
            // An empty region: the pointer goes through.
            let region = globals.compositor.create_region(queue, ());
            surface.set_input_region(Some(&region));
            region.destroy();
        }
        let viewport = globals
            .viewporter
            .map(|viewporter| viewporter.get_viewport(&surface, queue, ()));
        let xdg = globals.wm_base.get_xdg_surface(&surface, queue, id);
        let positioner = positioner(globals.wm_base, place, queue);
        let above = match parent {
            Parent::Popup(popup) => Some(&popup.xdg),
            Parent::Bar(_) => None,
        };
        let popup = xdg.get_popup(above, &positioner, queue, id);
        positioner.destroy();
        if let Parent::Bar(layer) = parent {
            layer.get_popup(&popup);
        }
        if grab.is_none() {
            // Without a buffer, to be configured.
            surface.commit();
        }
        Self {
            id,
            canvas: Canvas::new(surface, viewport),
            xdg,
            popup,
            place,
            at: (0, 0),
            configured: false,
            held: grab.map(|(seat, serial)| (seat.clone(), serial)),
            asked: false,
            awaiting: None,
            token: 0,
        }
    }

    /// Whether it is held and no sync has been asked for yet, which is then the caller's to do.
    pub fn ask(&mut self) -> bool {
        self.held.is_some() && !std::mem::replace(&mut self.asked, true)
    }

    /// Takes the grab and asks to be configured.
    pub fn start(&mut self) {
        if let Some((seat, serial)) = self.held.take() {
            // Before the first commit, as the protocol asks.
            self.popup.grab(&seat, serial);
            self.surface().commit();
        }
    }

    pub fn surface(&self) -> &wl_surface::WlSurface {
        self.canvas.surface()
    }

    /// Moves or resizes it, keeping what it shows until then. `false` if the compositor cannot,
    /// so that it has to be replaced.
    pub fn reposition(
        &mut self,
        place: Place,
        wm_base: &XdgWmBase,
        queue: &QueueHandle<App>,
    ) -> bool {
        if self.popup.version() < 3 {
            return false;
        }
        self.place = place;
        self.token += 1;
        self.awaiting = Some(self.token);
        let positioner = positioner(wm_base, place, queue);
        self.popup.reposition(&positioner, self.token);
        positioner.destroy();
        true
    }

    /// Whether [`Self::draw`] would draw.
    pub fn ready(&self) -> bool {
        self.configured && self.awaiting.is_none()
    }

    /// Whether the compositor has placed it, before which it is not to be moved.
    pub fn placed(&self) -> bool {
        self.configured
    }

    pub fn repositioned(&mut self, token: u32) {
        if self.awaiting == Some(token) {
            self.awaiting = None;
        }
    }

    pub fn configure(&mut self, serial: u32) {
        self.xdg.ack_configure(serial);
        self.configured = true;
        self.canvas.invalidate();
    }

    /// Shows `scene`, of the placed size, once the compositor is ready for it.
    pub fn draw(
        &mut self,
        scene: Scene,
        scale: u32,
        text: &mut Text,
        icons: &mut Icons,
        shm: &wl_shm::WlShm,
        queue: &QueueHandle<App>,
    ) {
        if self.configured && self.awaiting.is_none() {
            self.canvas
                .draw(scene, self.place.size, scale, text, icons, shm, queue);
        }
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        // The role before the surface, which the canvas destroys after this.
        self.popup.destroy();
        self.xdg.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_anchor_spans_the_bar_and_stays_on_it() {
        let item = |y, height| Rect {
            x: 5,
            y,
            width: 30,
            height,
        };
        let anchor = |y, height| {
            beside(Edge::Left, (42, 800), item(y, height)).map(|a| (a.x, a.y, a.width, a.height))
        };
        assert_eq!(anchor(6, 24), Some((0, 6, 42, 24)));
        assert_eq!(anchor(790, 34), Some((0, 790, 42, 10)));
        assert_eq!(anchor(-4, 24), Some((0, 0, 42, 20)));
        assert_eq!(anchor(800, 24), None);
    }

    #[test]
    fn a_horizontal_bar_is_spanned_the_other_way() {
        let item = |x, width| Rect {
            x,
            y: 5,
            width,
            height: 30,
        };
        let anchor = |x, width| {
            beside(Edge::Bottom, (800, 42), item(x, width)).map(|a| (a.x, a.y, a.width, a.height))
        };
        assert_eq!(anchor(6, 24), Some((6, 0, 24, 42)));
        assert_eq!(anchor(790, 34), Some((790, 0, 10, 42)));
        assert_eq!(anchor(-4, 24), Some((0, 0, 20, 42)));
        assert_eq!(anchor(800, 24), None);
    }
}
