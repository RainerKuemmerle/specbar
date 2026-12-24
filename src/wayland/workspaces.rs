//! `ext_workspace_manager_v1`: the workspaces of the compositor into
//! [`crate::workspaces::Workspaces`], and switching between them. Bound only when the IPC is
//! there to say which window is on which.

use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, event_created_child};
use wayland_protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1::{self as group, ExtWorkspaceGroupHandleV1 as Group},
    ext_workspace_handle_v1::{self as handle, ExtWorkspaceHandleV1 as Handle},
    ext_workspace_manager_v1::{self as manager, ExtWorkspaceManagerV1 as Manager},
};

use super::App;

pub const VERSION: u32 = 1;

/// The manager and the handle of each workspace, by the model's id.
#[derive(Default)]
pub struct ExtWorkspaces {
    pub manager: Option<Manager>,
    groups: Vec<Group>,
    handles: Vec<(u64, Handle)>,
}

impl ExtWorkspaces {
    fn id(&self, of: &Handle) -> Option<u64> {
        self.handles
            .iter()
            .find(|(_, h)| h == of)
            .map(|(id, _)| *id)
    }

    /// Asks for no more workspaces, and lets go of those known.
    pub fn stop(&mut self) {
        if let Some(manager) = self.manager.take() {
            manager.stop();
        }
        for (_, handle) in self.handles.drain(..) {
            handle.destroy();
        }
        for group in self.groups.drain(..) {
            group.destroy();
        }
    }

    /// Switches to the workspace.
    pub fn activate(&self, workspace: u64) {
        let Some(manager) = &self.manager else {
            return;
        };
        if let Some((_, handle)) = self.handles.iter().find(|(id, _)| *id == workspace) {
            handle.activate();
            manager.commit();
        }
    }
}

/// An array of words, as the `coordinates` event sends.
fn words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_ne_bytes(*w))
        .collect()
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
        if app.ext.manager.as_ref() != Some(proxy) {
            match event {
                manager::Event::Workspace { workspace } => workspace.destroy(),
                manager::Event::WorkspaceGroup { workspace_group } => workspace_group.destroy(),
                _ => {}
            }
            return;
        }
        match event {
            manager::Event::WorkspaceGroup { workspace_group } => {
                app.ext.groups.push(workspace_group);
            }
            manager::Event::Workspace { workspace } => match app.workspaces.add() {
                Some(id) => app.ext.handles.push((id, workspace)),
                None => workspace.destroy(),
            },
            manager::Event::Done => app.workspaces_done(),
            manager::Event::Finished => {
                for (_, handle) in app.ext.handles.drain(..) {
                    handle.destroy();
                }
                app.ext.manager = None;
                app.ext.groups.clear();
                app.workspaces.clear();
                app.tasks_changed();
            }
            // Groups: labwc has one, and the workspaces of all are shown.
            _ => {}
        }
    }

    event_created_child!(App, Manager, [
        manager::EVT_WORKSPACE_GROUP_OPCODE => (Group, ()),
        manager::EVT_WORKSPACE_OPCODE => (Handle, ()),
    ]);
}

impl Dispatch<Group, ()> for App {
    fn event(
        app: &mut Self,
        group: &Group,
        event: group::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Unless a stop has destroyed it already.
        if let group::Event::Removed = event
            && group.is_alive()
        {
            app.ext.groups.retain(|g| g != group);
            group.destroy();
        }
    }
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
        let Some(id) = app.ext.id(proxy) else {
            return;
        };
        match event {
            handle::Event::Name { name } => app.workspaces.set_name(id, name),
            handle::Event::Coordinates { coordinates } => {
                app.workspaces.set_coordinates(id, words(&coordinates));
            }
            handle::Event::State { state } => {
                let state = match state {
                    WEnum::Value(state) => state,
                    WEnum::Unknown(bits) => handle::State::from_bits_truncate(bits),
                };
                app.workspaces.set_state(
                    id,
                    state.contains(handle::State::Active),
                    state.contains(handle::State::Hidden),
                );
            }
            handle::Event::Removed => {
                app.workspaces.remove(id);
                app.ext.handles.retain(|(of, _)| *of != id);
                if proxy.is_alive() {
                    proxy.destroy();
                }
            }
            _ => {}
        }
    }
}
