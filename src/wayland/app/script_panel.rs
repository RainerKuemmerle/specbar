//! The panel of a script's item: a popup that grabs, as the calendar does, and shows what the
//! script's output hands over. It follows the output while it is open. What it looks like is
//! `script::view`.

use wayland_client::QueueHandle;
use wayland_client::protocol::wl_surface;

use super::{App, FALLBACK_HEIGHT, output_size};
use crate::config::Item;
use crate::layout::ItemId;
use crate::script::panel::Panel;
use crate::script::view::{self, Looks, View};
use crate::wayland::popup::{self, Kind, Parent, Place, Popup};

/// Popup ids of this panel are apart from those of menus, the other panels and tooltips.
const FIRST_ID: u32 = 1 << 28;

struct Open {
    bar: u32,
    item: ItemId,
    /// Of the script.
    name: String,
    popup: Popup,
    scale: u32,
    /// The height the panel may take.
    room: i32,
    /// What it shows, as the script said it, and as laid out.
    content: Panel,
    view: View,
    /// To be drawn again.
    stale: bool,
}

#[derive(Default)]
pub(super) struct ScriptPanelState {
    open: Option<Open>,
    /// The pointer is on it.
    pub(super) under: bool,
    popups: u32,
}

impl ScriptPanelState {
    pub(super) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Open on the bar `bar`.
    pub(super) fn on(&self, bar: u32) -> bool {
        self.open.as_ref().is_some_and(|o| o.bar == bar)
    }

    pub(super) fn has(&self, popup: u32) -> bool {
        self.open.as_ref().is_some_and(|o| o.popup.id == popup)
    }

    pub(super) fn popup(&mut self) -> Option<&mut Popup> {
        self.open.as_mut().map(|o| &mut o.popup)
    }

    pub(super) fn scale(&self) -> u32 {
        self.open
            .as_ref()
            .map_or(crate::paint::UNSCALED, |o| o.scale)
    }
}

impl App {
    /// The panel of the script `name` laid out, if there is one to lay out.
    fn script_panel_view(
        &mut self,
        name: &str,
        content: &Panel,
        room: i32,
        scale: u32,
    ) -> Option<View> {
        let table = self.config.scripts.get(name)?;
        let looks = Looks {
            menu: &self.config.menu,
            states: &table.states,
            glyph_family: &table.glyph_font.family,
        };
        Some(view::view(looks, content, room, scale, &mut self.text))
    }

    /// Opens the panel of the script `name` beside `item` of the bar under the pointer, for the
    /// click of `serial` and `seat`. Nothing if the script's output has none.
    pub(super) fn open_script_panel(
        &mut self,
        item: ItemId,
        name: &str,
        (serial, seat): (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        let Some(content) = self.scripts.state(name).0.and_then(|o| o.panel.clone()) else {
            return;
        };
        self.close_script_panel();
        self.close_calendar();
        self.close_volume_panel();
        self.close_menu();
        self.close_mistakes();
        let Some(id) = self.pointer_bar else {
            return;
        };
        let Some((scale, edge, anchor, room)) = self.outputs.iter().find_map(|o| {
            let bar = o.bar.as_ref().filter(|b| b.id == id)?;
            let target = bar.targets.iter().find(|t| t.id == item)?;
            let size = bar.size?;
            let anchor = popup::beside(bar.edge, size, target.rect)?;
            // Beside a horizontal bar, what it leaves of the output.
            let room = if bar.edge.horizontal() {
                let height = output_size(o).map_or(FALLBACK_HEIGHT, |(_, height)| height);
                (height - size.1).max(1)
            } else {
                size.1
            };
            Some((bar.scale(o.scale), bar.edge, anchor, room))
        }) else {
            return;
        };
        let Some(view) = self.script_panel_view(name, &content, room, scale) else {
            return;
        };
        let globals = &self.globals;
        let (Some(compositor), Some(wm_base)) = (&globals.compositor, &globals.wm_base) else {
            return;
        };
        let globals = popup::Globals {
            compositor,
            wm_base,
            viewporter: globals.viewporter.as_ref(),
        };
        let Some(bar) = self
            .outputs
            .iter()
            .filter_map(|o| o.bar.as_ref())
            .find(|b| b.id == id)
        else {
            return;
        };
        let place = Place {
            anchor,
            size: view.size,
            kind: Kind::Menu,
            edge,
        };
        let grab = self
            .seats
            .iter()
            .find(|s| s.name == seat)
            .map(|s| (&s.proxy, serial));
        self.script_panel.popups = self.script_panel.popups.wrapping_add(1) % FIRST_ID;
        let popup = Popup::new(
            FIRST_ID | self.script_panel.popups,
            place,
            &Parent::Bar(bar.layer()),
            grab,
            &globals,
            queue,
        );
        // No tooltip over or under it.
        self.tooltips.dismissed = true;
        self.close_tooltip();
        for bar in self.outputs.iter_mut().filter_map(|o| o.bar.as_mut()) {
            bar.popup = None;
        }
        self.script_panel.open = Some(Open {
            bar: id,
            item,
            name: name.to_owned(),
            popup,
            scale,
            room,
            content,
            view,
            stale: true,
        });
    }

    pub(super) fn close_script_panel(&mut self) {
        self.script_panel.under = false;
        if self.script_panel.open.take().is_some() {
            self.text.trim();
        }
    }

    /// Follows what the script says now, and draws the panel if it has changed.
    pub(super) fn update_script_panel(&mut self, queue: &QueueHandle<Self>) {
        let Some(open) = &self.script_panel.open else {
            return;
        };
        let (bar, item, name) = (open.bar, open.item, open.name.clone());
        let said = self.scripts.state(&name).0.and_then(|o| o.panel.as_ref());
        let shown = self
            .outputs
            .iter()
            .filter_map(|o| o.bar.as_ref())
            .any(|b| b.id == bar && b.targets.iter().any(|t| t.id == item));
        let ours = match self.item_of(bar, item) {
            Some(Item::Script(n)) => self.config.script_items.get(n) == Some(&name),
            _ => false,
        };
        // The content or the item is gone, and the panel with it.
        let Some(said) = said.filter(|_| shown && ours) else {
            return self.close_script_panel();
        };
        if *said != open.content {
            let content = said.clone();
            let (room, scale) = (open.room, open.scale);
            let Some(view) = self.script_panel_view(&name, &content, room, scale) else {
                return self.close_script_panel();
            };
            if let Some(open) = &mut self.script_panel.open {
                open.stale |= view != open.view;
                (open.content, open.view) = (content, view);
            }
        }
        let (Some(open), Some(shm), Some(wm_base)) = (
            &mut self.script_panel.open,
            &self.globals.shm,
            &self.globals.wm_base,
        ) else {
            return;
        };
        // Until it is placed there is nothing to draw on or to move.
        if !open.popup.placed() || !open.stale {
            return;
        }
        if open.view.size != open.popup.place.size {
            let place = Place {
                size: open.view.size,
                ..open.popup.place
            };
            if !open.popup.reposition(place, wm_base, queue) {
                // Too old a compositor to resize it.
                return self.close_script_panel();
            }
        }
        if open.popup.ready() {
            open.stale = false;
            open.popup.draw(
                open.view.scene.clone(),
                open.scale,
                &mut self.text,
                &mut self.icons,
                shm,
                queue,
            );
        }
    }

    /// Whether `surface` is the panel's, which then has the pointer.
    pub(super) fn script_panel_enter(&mut self, surface: &wl_surface::WlSurface) -> bool {
        let ours = |open: &Open| open.popup.surface() == surface;
        if !self.script_panel.open.as_ref().is_some_and(ours) {
            return false;
        }
        self.script_panel.under = true;
        self.pointer_bar = None;
        self.pointer.left();
        true
    }
}
