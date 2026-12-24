//! `zwlr_foreign_toplevel_management_v1`: the windows of the compositor into
//! [`crate::windows::Windows`], and the requests that act on them. The protocol is optional.

use wayland_client::protocol::{wl_seat, wl_surface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self as handle, ZwlrForeignToplevelHandleV1 as Handle},
    zwlr_foreign_toplevel_manager_v1::{self as manager, ZwlrForeignToplevelManagerV1 as Manager},
};

use super::App;
use crate::config::Action;
use crate::scene::Rect;
use crate::windows::WindowState;

/// Version 3 tells the parents.
pub const VERSION: u32 = 3;

/// The handle of each window, by the model's id.
#[derive(Default)]
pub struct Toplevels {
    /// While the windows are wanted.
    pub manager: Option<Manager>,
    handles: Vec<(u64, Handle)>,
}

impl Toplevels {
    fn id(&self, of: &Handle) -> Option<u64> {
        self.handles
            .iter()
            .find(|(_, h)| h == of)
            .map(|(id, _)| *id)
    }

    /// The object id and the window of each handle, by which the IPC names them.
    pub fn objects(&self) -> impl Iterator<Item = (u32, u64)> {
        self.handles
            .iter()
            .map(|(id, handle)| (handle.id().protocol_id(), *id))
    }

    /// Asks for what `action` means for a window in `state`, whose task is `active`. Nothing is
    /// asked for that already holds. `at` is where its task is, for minimize animations.
    pub fn act(
        &self,
        window: u64,
        (state, active): (WindowState, bool),
        action: Action,
        seat: &wl_seat::WlSeat,
        at: Option<(&wl_surface::WlSurface, Rect)>,
    ) {
        let Some((_, handle)) = self.handles.iter().find(|(id, _)| *id == window) else {
            return;
        };
        let action = match action {
            Action::ToggleIconify if active => Action::Iconify,
            Action::ToggleIconify => Action::Toggle,
            other => other,
        };
        match action {
            Action::Close => handle.close(),
            Action::Toggle if !active || state.minimized => {
                if state.minimized {
                    handle.unset_minimized();
                }
                handle.activate(seat);
            }
            Action::Iconify if !state.minimized => {
                if let Some((surface, rect)) = at {
                    handle.set_rectangle(surface, rect.x, rect.y, rect.width, rect.height);
                }
                handle.set_minimized();
            }
            Action::MaximizeRestore if state.maximized => handle.unset_maximized(),
            Action::MaximizeRestore => handle.set_maximized(),
            Action::Toggle | Action::Iconify | Action::ToggleIconify | Action::None => {}
        }
    }

    /// Asks for no more windows, and lets go of those known.
    pub fn stop(&mut self) {
        if let Some(manager) = self.manager.take() {
            manager.stop();
        }
        for (_, handle) in self.handles.drain(..) {
            handle.destroy();
        }
    }

    fn forget(&mut self, window: u64) {
        self.handles.retain(|(id, handle)| {
            if *id == window {
                handle.destroy();
            }
            *id != window
        });
    }
}

/// The `state` event: an array of words.
fn parse_state(bytes: &[u8]) -> WindowState {
    let mut state = WindowState::default();
    for word in bytes.as_chunks::<4>().0 {
        match handle::State::try_from(u32::from_ne_bytes(*word)) {
            Ok(handle::State::Maximized) => state.maximized = true,
            Ok(handle::State::Minimized) => state.minimized = true,
            Ok(handle::State::Activated) => state.activated = true,
            // Fullscreen, and what a newer compositor may add.
            _ => {}
        }
    }
    state
}

impl Dispatch<Manager, ()> for App {
    fn event(
        app: &mut Self,
        proxy: &Manager,
        event: manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // One that was stopped may still have events on the way.
        if app.toplevels.manager.as_ref() != Some(proxy) {
            if let manager::Event::Toplevel { toplevel } = event {
                toplevel.destroy();
            }
            return;
        }
        match event {
            manager::Event::Toplevel { toplevel } => match app.windows.add() {
                Some(id) => {
                    app.toplevels.handles.push((id, toplevel));
                    // The IPC can only place a handle that is there when asked.
                    app.ipc.want_tree();
                }
                None => toplevel.destroy(),
            },
            // No more events: what is listed would only grow stale.
            manager::Event::Finished => {
                app.toplevels.manager = None;
                for (_, handle) in app.toplevels.handles.drain(..) {
                    handle.destroy();
                }
                app.windows.clear();
                app.tasks_changed();
            }
            _ => {}
        }
    }

    event_created_child!(App, Manager, [
        manager::EVT_TOPLEVEL_OPCODE => (Handle, ()),
    ]);
}

impl Dispatch<Handle, ()> for App {
    fn event(
        app: &mut Self,
        proxy: &Handle,
        event: handle::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(id) = app.toplevels.id(proxy) else {
            return;
        };
        match event {
            handle::Event::Title { title } => app.windows.set_title(id, title),
            handle::Event::AppId { app_id } => app.windows.set_app_id(id, app_id),
            handle::Event::State { state } => app.windows.set_state(id, parse_state(&state)),
            handle::Event::Parent { parent } => {
                let parent = parent.filter(|p| p.is_alive());
                let parent = parent.and_then(|p| app.toplevels.id(&p));
                app.windows.set_parent(id, parent);
            }
            handle::Event::Done => app.window_done(id),
            handle::Event::Closed => {
                app.toplevels.forget(id);
                app.windows.remove(id);
                app.tasks_changed();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_are_words_and_unknown_ones_are_ignored() {
        let bytes: Vec<u8> = [1u32, 2, 99, 3]
            .iter()
            .flat_map(|w| w.to_ne_bytes())
            .chain([0, 0])
            .collect();
        assert_eq!(
            parse_state(&bytes),
            WindowState {
                maximized: false,
                minimized: true,
                activated: true,
            }
        );
        assert_eq!(parse_state(&[]), WindowState::default());
    }
}
