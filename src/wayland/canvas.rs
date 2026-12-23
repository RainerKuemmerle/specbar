//! A surface with its buffers, and what it shows.

use wayland_client::protocol::{wl_shm, wl_surface};
use wayland_client::{Proxy, QueueHandle};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;

use super::App;
use super::shm::Buffers;
use crate::icons::Icons;
use crate::paint::{self, UNSCALED};
use crate::scene::Scene;
use crate::text::Text;

pub struct Canvas {
    pub surface: wl_surface::WlSurface,
    /// Shows buffers of any scale; without it scales are whole.
    viewport: Option<WpViewport>,
    /// What the surface shows: scene, size and scale.
    drawn: Option<(Scene, (i32, i32), u32)>,
    buffers: Buffers,
}

impl Canvas {
    pub fn new(surface: wl_surface::WlSurface, viewport: Option<WpViewport>) -> Self {
        Self {
            surface,
            viewport,
            drawn: None,
            buffers: Buffers::default(),
        }
    }

    /// Draws the next time even an unchanged scene, as a configure event asks for.
    pub fn surface(&self) -> &wl_surface::WlSurface {
        &self.surface
    }

    pub fn invalidate(&mut self) {
        self.drawn = None;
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
        match &self.viewport {
            Some(viewport) => viewport.set_destination(size.0, size.1),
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

impl Drop for Canvas {
    fn drop(&mut self) {
        if let Some(viewport) = &self.viewport {
            viewport.destroy();
        }
        self.surface.destroy();
    }
}
