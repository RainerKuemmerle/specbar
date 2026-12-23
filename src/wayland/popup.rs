//! An `xdg_popup` of a bar's layer surface, beside one of its items: tooltips now, menus later.
//! It takes no input; a menu would have to set a region and grab.

use wayland_client::protocol::{wl_compositor, wl_shm};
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
use crate::icons::Icons;
use crate::scene::{Rect, Scene};
use crate::text::Text;

/// Where a popup goes: next to `anchor`, a rectangle of the parent, at this size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub anchor: Rect,
    pub size: (i32, i32),
}

/// The anchor for a popup of `item` on a bar of the given size: the item across the whole bar.
/// This and [`positioner`] are all that assumes a bar on the left edge.
pub fn beside((width, height): (i32, i32), item: Rect) -> Option<Rect> {
    let top = item.y.max(0);
    let bottom = item.y.saturating_add(item.height).min(height);
    (width > 0 && bottom > top).then_some(Rect {
        x: 0,
        y: top,
        width,
        height: bottom - top,
    })
}

/// To the right of the anchor, centred on it, and moved as needed to stay on the output.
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
    positioner.set_anchor(Anchor::Right);
    positioner.set_gravity(Gravity::Right);
    positioner
        .set_constraint_adjustment(ConstraintAdjustment::SlideX | ConstraintAdjustment::SlideY);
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
    /// Acknowledged a configure event, so that it may be drawn.
    configured: bool,
    /// The token of a reposition that is not yet in effect.
    awaiting: Option<u32>,
    token: u32,
}

impl Popup {
    pub fn new(
        id: u32,
        place: Place,
        parent: &ZwlrLayerSurfaceV1,
        globals: &Globals<'_>,
        queue: &QueueHandle<App>,
    ) -> Self {
        // Not a bar's surface, so no bar's id.
        let surface = globals.compositor.create_surface(queue, 0);
        // An empty region: the pointer goes through.
        let region = globals.compositor.create_region(queue, ());
        surface.set_input_region(Some(&region));
        region.destroy();
        let viewport = globals
            .viewporter
            .map(|viewporter| viewporter.get_viewport(&surface, queue, ()));
        let xdg = globals.wm_base.get_xdg_surface(&surface, queue, id);
        let positioner = positioner(globals.wm_base, place, queue);
        let popup = xdg.get_popup(None, &positioner, queue, id);
        positioner.destroy();
        parent.get_popup(&popup);
        // Without a buffer, to be configured.
        surface.commit();
        Self {
            id,
            canvas: Canvas::new(surface, viewport),
            xdg,
            popup,
            place,
            configured: false,
            awaiting: None,
            token: 0,
        }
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
        let anchor =
            |y, height| beside((42, 800), item(y, height)).map(|a| (a.x, a.y, a.width, a.height));
        assert_eq!(anchor(6, 24), Some((0, 6, 42, 24)));
        assert_eq!(anchor(790, 34), Some((0, 790, 42, 10)));
        assert_eq!(anchor(-4, 24), Some((0, 0, 42, 20)));
        assert_eq!(anchor(800, 24), None);
    }
}
