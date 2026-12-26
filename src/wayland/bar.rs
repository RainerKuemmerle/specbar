//! The layer surface on one output.

use wayland_client::QueueHandle;
use wayland_client::protocol::{wl_compositor, wl_output, wl_shm, wl_surface};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::WpFractionalScaleV1,
};
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
};
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

use super::App;
use super::canvas::Canvas;
use super::popup::{self, Place, Popup};
use crate::config::Edge;
use crate::icons::Icons;
use crate::layout::Target;
use crate::paint::UNSCALED;
use crate::scene::Scene;
use crate::text::Text;

/// Scales outside a quarter to eight times are not believed.
pub const SCALES: std::ops::RangeInclusive<u32> = UNSCALED / 4..=UNSCALED * 8;

pub struct Bar {
    /// Told apart from the bars before it, whose last events may still be queued.
    pub id: u32,
    /// The edge it is on and its thickness: each bar's own.
    pub edge: Edge,
    pub thickness: u32,
    /// The `[[monitor]]` section it follows.
    pub section: Option<usize>,
    canvas: Canvas,
    layer: ZwlrLayerSurfaceV1,
    fractional: Option<WpFractionalScaleV1>,
    pub popup: Option<Popup>,
    /// Whether the surface asks for the keyboard.
    keyboard: bool,
    /// While keep-awake is on.
    inhibitor: Option<ZwpIdleInhibitorV1>,
    /// The logical size, once configured.
    pub size: Option<(i32, i32)>,
    /// In 120ths, from `wp_fractional_scale_v1`.
    pub preferred_fraction: Option<u32>,
    /// From `wl_surface.preferred_buffer_scale`.
    pub preferred_scale: Option<u32>,
    pub targets: Vec<Target>,
}

impl Bar {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u32,
        (edge, thickness): (Edge, u32),
        output: &wl_output::WlOutput,
        compositor: &wl_compositor::WlCompositor,
        layer_shell: &ZwlrLayerShellV1,
        viewporter: Option<&WpViewporter>,
        fractional: Option<&WpFractionalScaleManagerV1>,
        queue: &QueueHandle<App>,
    ) -> Self {
        let surface = compositor.create_surface(queue, id);
        let layer = layer_shell.get_layer_surface(
            &surface,
            Some(output),
            Layer::Top,
            "specbar".to_owned(),
            queue,
            id,
        );
        layer.set_anchor(anchors(edge));
        let (width, height) = wanted(edge, thickness);
        layer.set_size(width, height);
        layer.set_exclusive_zone(thickness as i32);
        let (fractional, viewport) = viewporter
            .zip(fractional)
            .map(|(viewporter, manager)| {
                (
                    manager.get_fractional_scale(&surface, queue, id),
                    viewporter.get_viewport(&surface, queue, ()),
                )
            })
            .unzip();
        // Without a buffer, to be configured.
        surface.commit();
        Self {
            id,
            edge,
            thickness,
            section: None,
            canvas: Canvas::new(surface, viewport),
            layer,
            fractional,
            popup: None,
            keyboard: false,
            inhibitor: None,
            size: None,
            preferred_fraction: None,
            preferred_scale: None,
            targets: Vec::new(),
        }
    }

    /// Moves the bar to another edge or gives it another thickness, without ever giving up its
    /// reserved space.
    pub fn place(&mut self, (edge, thickness): (Edge, u32)) {
        if (edge, thickness) == (self.edge, self.thickness) {
            return;
        }
        let resized = wanted(edge, thickness) != wanted(self.edge, self.thickness);
        (self.edge, self.thickness) = (edge, thickness);
        self.popup = None;
        self.layer.set_anchor(anchors(edge));
        let (width, height) = wanted(edge, thickness);
        self.layer.set_size(width, height);
        self.layer.set_exclusive_zone(thickness as i32);
        // A new size is configured, and nothing is drawn until then.
        if resized {
            self.size = None;
            self.targets.clear();
        }
        self.redraw();
        self.canvas.surface.commit();
    }

    /// Draws the next time even an unchanged scene, whose pictures may have changed.
    pub fn redraw(&mut self) {
        self.canvas.invalidate();
    }

    /// A configure event must be answered with a commit, even if nothing changes.
    pub fn configure(&mut self, serial: u32, size: (i32, i32)) {
        self.layer.ack_configure(serial);
        self.size = Some(size);
        self.canvas.invalidate();
    }

    /// In 120ths; `output` is the output's integer scale.
    pub fn scale(&self, output: u32) -> u32 {
        let whole = self.preferred_scale.unwrap_or(output);
        let scale = self
            .preferred_fraction
            .unwrap_or(whole.saturating_mul(UNSCALED));
        scale.clamp(*SCALES.start(), *SCALES.end())
    }

    /// Shows `scene` unless the surface already does.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        scene: Scene,
        size: (i32, i32),
        scale: u32,
        text: &mut Text,
        icons: &mut Icons,
        shm: &wl_shm::WlShm,
        queue: &QueueHandle<App>,
    ) {
        self.canvas
            .draw(scene, size, scale, text, icons, shm, queue);
    }

    pub fn surface(&self) -> &wl_surface::WlSurface {
        &self.canvas.surface
    }

    /// A popup of this bar; replaces the one it had.
    pub fn open_popup(
        &mut self,
        id: u32,
        place: Place,
        globals: &popup::Globals<'_>,
        queue: &QueueHandle<App>,
    ) {
        self.popup = None;
        let parent = popup::Parent::Bar(&self.layer);
        self.popup = Some(Popup::new(id, place, &parent, None, globals, queue));
    }

    /// Asks for the keyboard, or gives it back. sway and niri give a popup's grab none
    /// without this.
    ///
    /// Exclusive, as neither gives an `on_demand` surface the keyboard before it is clicked.
    /// Before version 4 the request is a boolean, and this is its value for yes.
    pub fn set_keyboard(&mut self, wanted: bool) {
        if self.keyboard != wanted {
            self.keyboard = wanted;
            self.layer.set_keyboard_interactivity(if wanted {
                KeyboardInteractivity::Exclusive
            } else {
                KeyboardInteractivity::None
            });
            self.canvas.surface.commit();
        }
    }

    /// Keeps the session from going idle for as long as `with` is given.
    pub fn inhibit(&mut self, with: Option<(&ZwpIdleInhibitManagerV1, &QueueHandle<App>)>) {
        match with {
            Some((manager, queue)) if self.inhibitor.is_none() => {
                let surface = &self.canvas.surface;
                self.inhibitor = Some(manager.create_inhibitor(surface, queue, ()));
            }
            Some(_) => {}
            None => {
                if let Some(inhibitor) = self.inhibitor.take() {
                    inhibitor.destroy();
                }
            }
        }
    }

    pub fn layer(&self) -> &ZwlrLayerSurfaceV1 {
        &self.layer
    }
}

/// What a bar asks of the compositor: zero along the edge is as long as the output.
fn wanted(edge: Edge, thickness: u32) -> (u32, u32) {
    if edge.horizontal() {
        (0, thickness)
    } else {
        (thickness, 0)
    }
}

/// The edge itself, and the two that it runs between.
fn anchors(edge: Edge) -> Anchor {
    match edge {
        Edge::Left => Anchor::Top | Anchor::Bottom | Anchor::Left,
        Edge::Right => Anchor::Top | Anchor::Bottom | Anchor::Right,
        Edge::Top => Anchor::Left | Anchor::Right | Anchor::Top,
        Edge::Bottom => Anchor::Left | Anchor::Right | Anchor::Bottom,
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        // Popups go before their parent.
        self.popup = None;
        self.inhibit(None);
        if let Some(fractional) = &self.fractional {
            fractional.destroy();
        }
        self.layer.destroy();
        // The canvas then destroys the surface.
    }
}
