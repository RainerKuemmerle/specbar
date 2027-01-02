//! The keyboard of the seats. The bar has it only while a popup holds a grab: a menu, the
//! calendar, the volume, a script's panel or the window of the mistakes. So the keys that arrive
//! here are meant for that popup: Escape for any, the calendar's keys, and all of them for the
//! application menu and the volume panel, which read the keymap.
//!
//! labwc and Wayfire hand the keyboard over with the grab. sway and niri do not while the bar's
//! surface asks for none, so the bar of such a popup asks for it, exclusively, until the popup
//! is closed. niri keeps the keyboard where it is once a grab is taken, so it has to have moved
//! by then: the popup's grab waits for a `wl_display.sync` behind the request.
//! `specs/036-other-compositors/research.md` says what was tried.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use wayland_client::protocol::wl_keyboard;
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use zruntime::{Runtime, Shared};

use super::{App, Sync};
use crate::keymap::{Key, Modifiers};
use crate::wayland::popup::Popup;

/// Linux's code of the key, which Wayland sends as it is. Menus of tray items and the calendar
/// take it as it is, without the keymap.
const KEY_ESC: u32 = 1;
/// Faster than this no key repeats, per second.
const MAX_RATE: i32 = 100;

/// A key that is held down and repeats.
struct Held {
    code: u32,
    serial: u32,
    seat: u32,
    /// Until the first repeat, or the one after; `None` until it is armed.
    next: Option<Pin<Box<dyn Future<Output = ()>>>>,
    wait: Duration,
}

#[derive(Default)]
pub(super) struct Repeat {
    /// Keys a second, and milliseconds before the first repeat, as the compositor says.
    info: (i32, i32),
    held: Option<Held>,
    due: bool,
}

impl Repeat {
    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let Some(next) = self.held.as_mut().and_then(|h| h.next.as_mut()) else {
            return Poll::Pending;
        };
        std::task::ready!(next.as_mut().poll(cx));
        if let Some(held) = &mut self.held {
            held.next = None;
        }
        self.due = true;
        Poll::Ready(())
    }

    pub(super) fn stop(&mut self) {
        self.held = None;
        self.due = false;
    }
}

impl App {
    /// The popups that take a grab: all but tooltips.
    pub(super) fn grab_popups(&mut self) -> impl Iterator<Item = &mut Popup> {
        self.menus
            .popups()
            .chain(self.calendar.win.popup())
            .chain(self.panel.win.popup())
            .chain(self.script_panel.popup())
            .chain(self.mistakes.popup())
    }

    /// Has the bar with such a popup ask for the keyboard, and every other bar give it back,
    /// however its popup went. Lets a popup that is new take its grab once the compositor has
    /// seen that.
    pub(super) fn update_keyboard(&mut self, queue: &QueueHandle<Self>) {
        let ask = self
            .grab_popups()
            .fold(false, |ask, popup| popup.ask() | ask);
        let (menus, calendar) = (&self.menus, &self.calendar.win);
        let (panel, script_panel) = (&self.panel.win, &self.script_panel);
        let mistakes = &self.mistakes;
        for bar in self.outputs.iter_mut().filter_map(|o| o.bar.as_mut()) {
            bar.set_keyboard(
                menus.open_on(bar.id)
                    || calendar.on(bar.id)
                    || panel.on(bar.id)
                    || script_panel.on(bar.id)
                    || mistakes.on(bar.id),
            );
        }
        if ask && let Some(connection) = &self.connection {
            connection.display().sync(queue, Sync::Grab);
        }
    }

    /// Steps back from what has the keyboard: the innermost submenu, then the menu.
    fn escape(&mut self) {
        if self.mistakes.is_open() {
            self.close_mistakes();
        } else if self.script_panel.is_open() {
            self.close_script_panel();
        } else if self.panel.win.is_open() {
            self.close_volume_panel();
        } else if self.calendar.win.is_open() {
            self.close_calendar();
        } else {
            self.menu_escape();
        }
    }

    fn key_pressed(&mut self, code: u32, serial: u32, seat: u32, queue: &QueueHandle<Self>) {
        self.repeat.stop();
        if self.panel.win.is_open() {
            let (rate, delay) = self.repeat.info;
            if self.panel_key(code, (serial, seat), queue) && rate > 0 {
                let delay = Duration::from_millis(delay.max(0).unsigned_abs().into());
                self.repeat.held = Some(Held {
                    code,
                    serial,
                    seat,
                    next: None,
                    wait: delay,
                });
            }
            return;
        }
        if !self.app_menu_open() {
            if code == KEY_ESC {
                self.escape();
            } else {
                self.calendar_key(code);
            }
            return;
        }
        let key = self.app_menu.keymap.press(code);
        let Some(key) = key else {
            // Without a keymap Escape still closes.
            if code == KEY_ESC {
                self.app_key(Key::Escape, (serial, seat), queue);
            }
            return;
        };
        // What starts or opens something is not to be done again by holding the key.
        let once = matches!(key, Key::Enter | Key::Escape | Key::Left | Key::Right);
        let (rate, delay) = self.repeat.info;
        if !once && rate > 0 && self.app_menu.keymap.repeats(code) {
            let delay = Duration::from_millis(delay.max(0).unsigned_abs().into());
            self.repeat.held = Some(Held {
                code,
                serial,
                seat,
                next: None,
                wait: delay,
            });
        }
        self.app_key(key, (serial, seat), queue);
    }

    /// Types the held key again when its time has come.
    pub(super) fn update_repeat(&mut self, queue: &QueueHandle<Self>) {
        if !std::mem::take(&mut self.repeat.due) {
            return;
        }
        let rate = self.repeat.info.0.clamp(1, MAX_RATE);
        let Some(held) = &mut self.repeat.held else {
            return;
        };
        held.wait = Duration::from_secs(1) / rate.unsigned_abs();
        let (code, input) = (held.code, (held.serial, held.seat));
        if self.panel.win.is_open() {
            self.panel_key(code, input, queue);
            return;
        }
        match self.app_menu.keymap.press(code) {
            Some(key) if self.app_menu_open() => self.app_key(key, input, queue),
            _ => self.repeat.stop(),
        }
    }
}

impl Repeat {
    /// Starts the wait for the next repeat. Only once all else is done: a wait that is over
    /// before the loop sleeps would leave no turn for anything else.
    pub(super) fn arm(&mut self, runtime: &Runtime<Shared>) {
        if let Some(held) = &mut self.held
            && held.next.is_none()
        {
            held.next = Some(Box::pin(runtime.sleep(held.wait)));
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, u32> for App {
    fn event(
        app: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        seat: &u32,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        match event {
            // Kept, and compiled only when the application menu is typed into.
            wl_keyboard::Event::Keymap { format, fd, size } => {
                if format == WEnum::Value(wl_keyboard::KeymapFormat::XkbV1) {
                    app.app_menu.keymap.set_source(fd, size);
                } else {
                    app.app_menu.keymap.forget();
                }
            }
            wl_keyboard::Event::Key {
                serial,
                key,
                state: WEnum::Value(state),
                ..
            } => {
                if state == wl_keyboard::KeyState::Pressed {
                    app.key_pressed(key, serial, *seat, queue);
                } else if app.repeat.held.as_ref().is_some_and(|h| h.code == key) {
                    app.repeat.stop();
                }
            }
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => app.app_menu.keymap.set_modifiers(Modifiers {
                depressed: mods_depressed,
                latched: mods_latched,
                locked: mods_locked,
                group,
            }),
            wl_keyboard::Event::RepeatInfo { rate, delay } => app.repeat.info = (rate, delay),
            wl_keyboard::Event::Leave { .. } => app.repeat.stop(),
            _ => {}
        }
    }
}
