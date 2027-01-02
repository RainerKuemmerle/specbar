//! What the popups that grab share, menus apart, which have submenus: the calendar, the volume,
//! a script's panel and the window of the mistakes. At most one of them is open.

use std::ops::{Deref, DerefMut};

use wayland_client::QueueHandle;
use wayland_protocols::xdg::shell::client::xdg_wm_base::XdgWmBase;

use super::{App, FALLBACK_OUTPUT, output_size};
use crate::config::Edge;
use crate::layout::ItemId;
use crate::scene::Rect;
use crate::wayland::popup::{self, Kind, Parent, Place, Popup};

/// One that is open, with what it is of its own.
pub(super) struct Open<T> {
    pub(super) bar: u32,
    pub(super) popup: Popup,
    pub(super) scale: u32,
    pub(super) own: T,
}

impl<T> Deref for Open<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.own
    }
}

impl<T> DerefMut for Open<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.own
    }
}

impl<T> Open<T> {
    /// Gives the popup another size. `false` if the compositor is too old for that.
    pub(super) fn resize(
        &mut self,
        size: (i32, i32),
        wm_base: &XdgWmBase,
        queue: &QueueHandle<App>,
    ) -> bool {
        let place = Place {
            size,
            ..self.popup.place
        };
        size == self.popup.place.size || self.popup.reposition(place, wm_base, queue)
    }
}

/// A popup of one of these kinds, which may be open.
pub(super) struct Panel<T> {
    pub(super) open: Option<Open<T>>,
    /// The pointer is on it.
    pub(super) under: bool,
    popups: u32,
}

impl<T> Default for Panel<T> {
    fn default() -> Self {
        Self {
            open: None,
            under: false,
            popups: 0,
        }
    }
}

impl<T> Panel<T> {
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

    /// The id of the next popup. Each kind has its `first`, and so ids apart from the others'.
    pub(super) fn next_id(&mut self, first: u32) -> u32 {
        self.popups = self.popups.wrapping_add(1) % first;
        first | self.popups
    }
}

impl App {
    /// The scale and edge of the bar `bar` and what a popup beside it may take of its output:
    /// what the bar leaves of it, and along the bar as much as that has itself.
    pub(super) fn room_beside(&self, bar: u32) -> Option<(u32, Edge, (i32, i32))> {
        self.outputs.iter().find_map(|o| {
            let bar = o.bar.as_ref().filter(|b| b.id == bar)?;
            let size = bar.size?;
            let output = output_size(o).unwrap_or(FALLBACK_OUTPUT);
            let room = if bar.edge.horizontal() {
                (size.0, output.1 - size.1)
            } else {
                (output.0 - size.0, size.1)
            };
            Some((bar.scale(o.scale), bar.edge, room))
        })
    }

    /// The scale of the bar `bar` and the height that a popup beside it may have.
    pub(super) fn height_beside(&self, bar: u32) -> Option<(u32, i32)> {
        let (scale, edge, (_, height)) = self.room_beside(bar)?;
        let least = if edge.horizontal() { 1 } else { height };
        Some((scale, height.max(least)))
    }

    /// Where a popup of the item of the bar `bar` that `item` picks hangs.
    pub(super) fn anchor_of(&self, bar: u32, item: impl Fn(ItemId) -> bool) -> Option<Rect> {
        let mut bars = self.outputs.iter().filter_map(|o| o.bar.as_ref());
        let bar = bars.find(|b| b.id == bar)?;
        let target = bar.targets.iter().find(|t| item(t.id))?;
        popup::beside(bar.edge, bar.size?, target.rect)
    }

    /// A popup of `size` beside `anchor` of the bar `bar` that grabs for the click of `serial`
    /// and `seat`, in place of any tooltip.
    pub(super) fn grab_popup(
        &mut self,
        bar: u32,
        anchor: Rect,
        size: (i32, i32),
        (serial, seat): (u32, u32),
        id: u32,
        queue: &QueueHandle<Self>,
    ) -> Option<Popup> {
        let globals = &self.globals;
        let globals = popup::Globals {
            compositor: globals.compositor.as_ref()?,
            wm_base: globals.wm_base.as_ref()?,
            viewporter: globals.viewporter.as_ref(),
        };
        let mut bars = self.outputs.iter().filter_map(|o| o.bar.as_ref());
        let bar = bars.find(|b| b.id == bar)?;
        let place = Place {
            anchor,
            size,
            kind: Kind::Menu,
            edge: bar.edge,
        };
        let grab = self
            .seats
            .iter()
            .find(|s| s.name == seat)
            .map(|s| (&s.proxy, serial));
        let parent = Parent::Bar(bar.layer());
        let popup = Popup::new(id, place, &parent, grab, &globals, queue);
        self.dismiss_tooltip();
        Some(popup)
    }

    /// No tooltip over or under a popup that grabs.
    pub(super) fn dismiss_tooltip(&mut self) {
        self.tooltips.dismissed = true;
        self.close_tooltip();
        for bar in self.outputs.iter_mut().filter_map(|o| o.bar.as_mut()) {
            bar.popup = None;
        }
    }

    /// Closes the popups that grab, menus apart.
    pub(super) fn close_panels(&mut self) {
        self.close_calendar();
        self.close_volume_panel();
        self.close_script_panel();
        self.close_mistakes();
    }

    /// Closes all popups that grab.
    pub(super) fn close_popups(&mut self) {
        self.close_menu();
        self.close_panels();
    }

    /// Closes what hangs on the bar `bar`, before its surface goes.
    pub(super) fn close_popups_on(&mut self, bar: u32) {
        if self.menus.on(bar) {
            self.close_menu();
        }
        if self.calendar.win.on(bar) {
            self.close_calendar();
        }
        if self.panel.win.on(bar) {
            self.close_volume_panel();
        }
        if self.script_panel.on(bar) {
            self.close_script_panel();
        }
        if self.mistakes.on(bar) {
            self.close_mistakes();
        }
    }
}
