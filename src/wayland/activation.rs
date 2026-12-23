//! Starting commands with an `xdg-activation-v1` token, so that their window gets the focus.
//! A command waits for its token, but never for long, and starts without one if need be.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::process::Command;
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::Duration;

use wayland_client::protocol::{wl_seat, wl_surface};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::xdg::activation::v1::client::{
    xdg_activation_token_v1::{self, XdgActivationTokenV1},
    xdg_activation_v1::XdgActivationV1,
};
use zruntime::{Runtime, Shared, Sleep};

use super::App;
use crate::launcher;
use crate::spawn::Children;

/// How long a click waits for its token.
const PATIENCE: Duration = Duration::from_secs(1);
/// Clicks beyond this many waiting ones start without a token.
const MAX_PENDING: usize = 8;
/// A longer token is not believed.
const MAX_TOKEN: usize = 4096;

/// What a click gives the token request.
pub struct Click<'a> {
    pub serial: u32,
    pub seat: &'a wl_seat::WlSeat,
    pub surface: &'a wl_surface::WlSurface,
}

struct Pending {
    id: u32,
    token: XdgActivationTokenV1,
    command: Command,
    deadline: Pin<Box<Sleep<Shared>>>,
}

pub struct Activation {
    pub manager: Option<XdgActivationV1>,
    runtime: Runtime<Shared>,
    children: Rc<RefCell<Children>>,
    pending: Vec<Pending>,
    next: u32,
}

impl Activation {
    pub fn new(runtime: &Runtime<Shared>, children: Rc<RefCell<Children>>) -> Self {
        Self {
            manager: None,
            runtime: runtime.clone(),
            children,
            pending: Vec::new(),
            next: 0,
        }
    }

    /// Starts `command` once the compositor has given a token for `click`, or without one.
    pub fn launch(&mut self, command: Command, click: Option<Click<'_>>, queue: &QueueHandle<App>) {
        let (Some(manager), Some(click)) = (&self.manager, click) else {
            return self.start(command, None);
        };
        if self.pending.len() >= MAX_PENDING {
            return self.start(command, None);
        }
        self.next = self.next.wrapping_add(1);
        let token = manager.get_activation_token(queue, self.next);
        token.set_serial(click.serial, click.seat);
        token.set_surface(click.surface);
        token.commit();
        self.pending.push(Pending {
            id: self.next,
            token,
            command,
            deadline: Box::pin(self.runtime.sleep(PATIENCE)),
        });
    }

    fn done(&mut self, id: u32, token: &str) {
        let Some(index) = self.pending.iter().position(|p| p.id == id) else {
            return;
        };
        let pending = self.pending.remove(index);
        pending.token.destroy();
        self.start(pending.command, usable(token));
    }

    /// Starts the commands whose token did not come in time.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let mut woken = Poll::Pending;
        let mut index = 0;
        while index < self.pending.len() {
            if self.pending[index].deadline.as_mut().poll(cx).is_pending() {
                index += 1;
                continue;
            }
            let pending = self.pending.remove(index);
            pending.token.destroy();
            self.start(pending.command, None);
            woken = Poll::Ready(());
        }
        woken
    }

    fn start(&self, mut command: Command, token: Option<&str>) {
        launcher::set_token(&mut command, token);
        let program = command.get_program().to_owned();
        if let Err(e) = self.children.borrow_mut().spawn(command) {
            eprintln!("specbar: cannot run {program:?}: {e}");
        }
    }
}

/// A token that can be an environment variable.
fn usable(token: &str) -> Option<&str> {
    (!token.is_empty() && token.len() <= MAX_TOKEN && !token.contains('\0')).then_some(token)
}

impl Dispatch<XdgActivationTokenV1, u32> for App {
    fn event(
        app: &mut Self,
        _: &XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token } = event {
            app.activation.done(*id, &token);
        }
    }
}

delegate_noop!(App: XdgActivationV1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tokens_that_fit_a_variable_are_passed_on() {
        assert_eq!(usable("abc"), Some("abc"));
        for bad in ["", "a\0b", &"x".repeat(MAX_TOKEN + 1)] {
            assert_eq!(usable(bad), None);
        }
    }
}
