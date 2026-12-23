//! The layer surface on one output.

use wayland_client::protocol::{wl_compositor, wl_output, wl_shm, wl_surface};
use wayland_client::{Proxy, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::WpFractionalScaleV1,
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{Anchor, ZwlrLayerSurfaceV1},
};

use super::App;
use super::shm::Buffers;
use crate::icons::Icons;
use crate::layout::Target;
use crate::paint::{self, UNSCALED};
use crate::scene::Scene;
use crate::text::Text;

/// Scales outside a quarter to eight times are not believed.
pub const SCALES: std::ops::RangeInclusive<u32> = UNSCALED / 4..=UNSCALED * 8;

pub struct Bar {
    /// Told apart from the bars before it, whose last events may still be queued.
    pub id: u32,
    pub surface: wl_surface::WlSurface,
    layer: ZwlrLayerSurfaceV1,
    fractional: Option<(WpFractionalScaleV1, WpViewport)>,
    /// The logical size, once configured.
    pub size: Option<(i32, i32)>,
    /// In 120ths, from `wp_fractional_scale_v1`.
    pub preferred_fraction: Option<u32>,
    /// From `wl_surface.preferred_buffer_scale`.
    pub preferred_scale: Option<u32>,
    pub targets: Vec<Target>,
    /// What the surface shows: scene, size and scale.
    drawn: Option<(Scene, (i32, i32), u32)>,
    buffers: Buffers,
}

impl Bar {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u32,
        width: u32,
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
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left);
        layer.set_size(width, 0);
        layer.set_exclusive_zone(width as i32);
        let fractional = viewporter.zip(fractional).map(|(viewporter, manager)| {
            (
                manager.get_fractional_scale(&surface, queue, id),
                viewporter.get_viewport(&surface, queue, ()),
            )
        });
        // Without a buffer, to be configured.
        surface.commit();
        Self {
            id,
            surface,
            layer,
            fractional,
            size: None,
            preferred_fraction: None,
            preferred_scale: None,
            targets: Vec::new(),
            drawn: None,
            buffers: Buffers::default(),
        }
    }

    /// A configure event must be answered with a commit, even if nothing changes.
    pub fn configure(&mut self, serial: u32, size: (i32, i32)) {
        self.layer.ack_configure(serial);
        self.size = Some(size);
        self.drawn = None;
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
        if self
            .drawn
            .as_ref()
            .is_some_and(|d| d.0 == scene && d.1 == size && d.2 == scale)
        {
            return;
        }
        let Some(image) = paint::paint(&scene, size.0, size.1, scale, text, icons) else {
            return;
        };
        let buffer = match self.buffers.write(&image, shm, queue) {
            Ok(Some(buffer)) => buffer,
            // All are in use: the next release leads here again.
            Ok(None) => return,
            Err(e) => {
                eprintln!("specbar: cannot create a buffer: {e}");
                return;
            }
        };
        match &self.fractional {
            Some((_, viewport)) => viewport.set_destination(size.0, size.1),
            // Scales are whole without a viewport.
            None if self.surface.version() >= 3 => {
                self.surface.set_buffer_scale((scale / UNSCALED) as i32);
            }
            None => {}
        }
        self.surface.attach(Some(&buffer), 0, 0);
        if self.surface.version() >= 4 {
            self.surface
                .damage_buffer(0, 0, image.width as i32, image.height as i32);
        } else {
            self.surface.damage(0, 0, size.0, size.1);
        }
        self.surface.commit();
        self.drawn = Some((scene, size, scale));
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        if let Some((fractional, viewport)) = &self.fractional {
            fractional.destroy();
            viewport.destroy();
        }
        self.layer.destroy();
        self.surface.destroy();
    }
}
