//! The window of the configuration's mistakes: a popup that grabs, opened by a click on the
//! sign. It follows the file while it is open, and goes once the file is right. What it looks
//! like is `crate::mistakes`.

use std::rc::Rc;

use wayland_client::QueueHandle;
use wayland_client::protocol::wl_surface;

use super::App;
use super::panel;
use crate::layout::SIGN;
use crate::mistakes::{self, List, Looks, View};

/// Popup ids of this window are apart from those of menus, panels and tooltips.
const FIRST_ID: u32 = 1 << 27;

type Open = panel::Open<Shown>;

pub(super) struct Shown {
    /// What it may take of the output.
    room: (i32, i32),
    /// What it shows, and as laid out.
    list: Rc<List>,
    view: View,
    /// To be drawn again.
    stale: bool,
}

pub(super) type MistakesState = panel::Panel<Shown>;

impl App {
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
    pub(super) fn open_mistakes(&mut self, id: u32, input: (u32, u32), queue: &QueueHandle<Self>) {
        self.close_popups();
        let Some(list) = self.trouble.as_ref().map(|t| t.list.clone()) else {
            return;
        };
        let Some((scale, _, room)) = self.room_beside(id) else {
            return;
        };
        let view = self.mistakes_view(&list, room, scale);
        let Some(anchor) = self.anchor_of(id, |t| t == SIGN) else {
            return;
        };
        let popup_id = self.mistakes.next_id(FIRST_ID);
        let Some(popup) = self.grab_popup(id, anchor, view.size, input, popup_id, queue) else {
            return;
        };
        let own = Shown {
            room,
            list,
            view,
            stale: true,
        };
        self.mistakes.open = Some(Open {
            bar: id,
            popup,
            scale,
            own,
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
        let now = self.room_beside(open.bar);
        let (scale, room) = now.map_or((open.scale, open.room), |(scale, _, room)| (scale, room));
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
        if !open.resize(open.view.size, wm_base, queue) {
            return self.close_mistakes();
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
