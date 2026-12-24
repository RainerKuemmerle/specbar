//! The user's own buttons: which one is where, its tooltip, and what the mouse runs.

use wayland_client::QueueHandle;

use super::{App, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, Cell};
use crate::config::{Item, LeftClick};
use crate::layout::{ItemId, Part};

impl App {
    /// The name of the button that `item` is, among the launcher's icons or in a box.
    pub(super) fn button_at(&self, bar: u32, item: ItemId) -> Option<&str> {
        let Part::Entry(index) = item.part else {
            return None;
        };
        match self.item_of(bar, item)? {
            Item::Launcher => match self.entries.as_ref()?.launcher.get(index)? {
                Cell::Button(name) => Some(name),
                Cell::App(_) => None,
            },
            Item::Buttons(n) => Some(self.config.button_boxes.get(n)?.get(index)?),
            _ => None,
        }
    }

    pub(super) fn button_tooltip(&self, name: &str) -> Option<String> {
        Some(self.config.buttons.get(name)?.tooltip.clone())
    }

    pub(super) fn button_click(
        &mut self,
        (bar, item): (u32, ItemId),
        name: &str,
        button: u32,
        input: (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        let Some(config) = self.config.buttons.get(name) else {
            return;
        };
        let command = match button {
            BTN_LEFT => match &config.left {
                LeftClick::Run(command) => Some(command),
                LeftClick::Apps => return self.open_app_menu(bar, item, input, queue),
            },
            BTN_MIDDLE => config.middle_command.as_ref(),
            BTN_RIGHT => config.right_command.as_ref(),
            _ => None,
        };
        if let Some(command) = command.cloned() {
            self.launch_shell(&command, Some(input), queue);
        }
    }

    /// One run for each notch, negative for up. The wheel has no serial for a token.
    pub(super) fn button_scroll(&mut self, name: &str, notches: i32, queue: &QueueHandle<Self>) {
        let Some(config) = self.config.buttons.get(name) else {
            return;
        };
        let command = if notches < 0 {
            &config.scroll_up_command
        } else {
            &config.scroll_down_command
        };
        if let Some(command) = command.clone() {
            for _ in 0..notches.unsigned_abs() {
                self.launch_shell(&command, None, queue);
            }
        }
    }
}
