//! The keyboard layout's item: its text and tooltip, and the wheel over it. The IPC says what the
//! layouts are and switches them.

use super::App;
use crate::config;
use crate::ipc::client::Step;
use crate::ipc::protocol::Layouts;
use crate::text::{LineMetrics, Text};
use crate::tooltip;
use crate::xkb::{self, Registry};

/// Of the tooltip.
const MAX_CHARS: usize = 256;

#[derive(Default)]
pub(super) struct LayoutState {
    /// What the item shows, as the IPC said last.
    layouts: Option<Layouts>,
    /// Read when the first name is needed.
    registry: Option<Registry>,
    metrics: Option<LineMetrics>,
}

impl LayoutState {
    /// The short name of the active layout, if there is another to switch to.
    pub(super) fn text(&mut self, table: &config::KeyboardLayout) -> Option<String> {
        let full = self.layouts.as_ref()?.switchable()?;
        let registry = self
            .registry
            .get_or_insert_with(|| Registry::load(&xkb::directories()));
        Some(registry.short(full, &table.names))
    }

    /// Of the font, which is read only once there is a name to show.
    pub(super) fn metrics(
        &mut self,
        fonts: &mut Text,
        table: &config::KeyboardLayout,
    ) -> LineMetrics {
        *self
            .metrics
            .get_or_insert_with(|| fonts.line_metrics(&table.font))
    }
}

impl App {
    /// Redraw if the IPC says something new of the layouts.
    pub(super) fn layouts_changed(&mut self) {
        let layouts = self.ipc.layouts();
        if self.keyboard.layouts.as_ref() != layouts {
            self.keyboard.layouts = layouts.cloned();
            self.dirty = true;
        }
    }

    /// The full name of the active layout.
    pub(super) fn keyboard_layout_tooltip(&self) -> Option<String> {
        let full = self.keyboard.layouts.as_ref()?.switchable()?;
        self.config
            .keyboard_layout
            .tooltip
            .then(|| tooltip::one_line(full, MAX_CHARS))
    }

    /// Down is the next layout, up the previous one.
    pub(super) fn keyboard_layout_scroll(&mut self, notches: i32) {
        match notches.signum() {
            1 => self.ipc.switch(Step::Next),
            -1 => self.ipc.switch(Step::Previous),
            _ => {}
        }
    }
}
