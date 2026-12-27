//! The window of the configuration's mistakes: a popup that grabs, opened by a click on the
//! sign. It follows the file while it is open, and goes once the file is right. What it looks
//! like is `crate::mistakes`.

use std::rc::Rc;

use wayland_client::QueueHandle;
use wayland_client::protocol::wl_surface;

use super::{App, FALLBACK_OUTPUT, output_size};
use crate::layout::SIGN;
use crate::mistakes::{self, List, Looks, View};
use crate::wayland::popup::{self, Kind, Parent, Place, Popup};

/// Popup ids of this window are apart from those of menus, panels and tooltips.
const FIRST_ID: u32 = 1 << 27;

struct Open {
    bar: u32,
    popup: Popup,
    scale: u32,
    /// What it may take of the output.
    room: (i32, i32),
    /// What it shows, and as laid out.
    list: Rc<List>,
    view: View,
    /// To be drawn again.
    stale: bool,
}

#[derive(Default)]
pub(super) struct MistakesState {
    open: Option<Open>,
    /// The pointer is on it.
    pub(super) under: bool,
    popups: u32,
}

impl MistakesState {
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
    /// The scale of the bar `bar` and what a popup beside it may take of its output: what the
    /// bar leaves of it, and along the bar as much as that has itself.
    fn mistakes_room(&self, bar: u32) -> Option<(u32, (i32, i32))> {
        self.outputs.iter().find_map(|o| {
            let bar = o.bar.as_ref().filter(|b| b.id == bar)?;
            let size = bar.size?;
            let output = output_size(o).unwrap_or(FALLBACK_OUTPUT);
            let room = if bar.edge.horizontal() {
                (size.0, output.1 - size.1)
            } else {
                (output.0 - size.0, size.1)
            };
            Some((bar.scale(o.scale), room))
        })
    }

    fn mistakes_view(&mut self, list: &List, room: (i32, i32), scale: u32) -> View {
        let looks = Looks {
            menu: &self.config.menu,
            alert: self.config.alert_color,
        };
        let command = self.source.check_command();
        mistakes::view(
            looks,
            &self.words,
            &command,
            list,
            room,
            scale,
            &mut self.text,
        )
    }

    /// Opens the window beside the sign of the bar `id`, for the click of `serial` and `seat`.
    pub(super) fn open_mistakes(
        &mut self,
        id: u32,
        (serial, seat): (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        self.close_mistakes();
        self.close_calendar();
        self.close_volume_panel();
        self.close_script_panel();
        self.close_menu();
        let Some(list) = self.trouble.as_ref().map(|t| t.list.clone()) else {
            return;
        };
        let Some((scale, room)) = self.mistakes_room(id) else {
            return;
        };
        let view = self.mistakes_view(&list, room, scale);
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
        let sign = bar.targets.iter().find(|t| t.id == SIGN);
        let anchor = sign
            .zip(bar.size)
            .and_then(|(sign, size)| popup::beside(bar.edge, size, sign.rect));
        let Some(anchor) = anchor else {
            return;
        };
        let place = Place {
            anchor,
            size: view.size,
            kind: Kind::Menu,
            edge: bar.edge,
        };
        let grab = self
            .seats
            .iter()
            .find(|s| s.name == seat)
            .map(|s| (&s.proxy, serial));
        self.mistakes.popups = self.mistakes.popups.wrapping_add(1) % FIRST_ID;
        let popup = Popup::new(
            FIRST_ID | self.mistakes.popups,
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
        self.mistakes.open = Some(Open {
            bar: id,
            popup,
            scale,
            room,
            list,
            view,
            stale: true,
        });
    }

    pub(super) fn close_mistakes(&mut self) {
        self.mistakes.under = false;
        if self.mistakes.open.take().is_some() {
            self.text.trim();
        }
    }

    /// Follows the file and the output, and draws the window if it has changed.
    pub(super) fn update_mistakes(&mut self, queue: &QueueHandle<Self>) {
        let Some(open) = &self.mistakes.open else {
            return;
        };
        // The file is right, and the window goes.
        let Some(trouble) = &self.trouble else {
            return self.close_mistakes();
        };
        let now = self.mistakes_room(open.bar);
        let (scale, room) = now.unwrap_or((open.scale, open.room));
        if trouble.list != open.list || (scale, room) != (open.scale, open.room) {
            let list = trouble.list.clone();
            let view = self.mistakes_view(&list, room, scale);
            if let Some(open) = &mut self.mistakes.open {
                open.stale |= view != open.view || scale != open.scale;
                (open.list, open.view) = (list, view);
                (open.scale, open.room) = (scale, room);
            }
        }
        let (Some(open), Some(shm), Some(wm_base)) = (
            &mut self.mistakes.open,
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
                return self.close_mistakes();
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

    /// Whether `surface` is the window's, which then has the pointer.
    pub(super) fn mistakes_enter(&mut self, surface: &wl_surface::WlSurface) -> bool {
        let ours = |open: &Open| open.popup.surface() == surface;
        if !self.mistakes.open.as_ref().is_some_and(ours) {
            return false;
        }
        self.mistakes.under = true;
        self.pointer_bar = None;
        self.pointer.left();
        true
    }
}
