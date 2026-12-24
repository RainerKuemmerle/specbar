//! The keyboard of the seats. The bar's surfaces never ask for it: it has it only while a popup
//! holds a grab, such as a menu, for which the compositor hands it over. So the keys that arrive
//! here are meant for that popup: Escape for any, and the calendar's keys.

use wayland_client::protocol::wl_keyboard;
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};

use super::App;

/// Linux's code of the key, which Wayland sends as it is. The keymap is not consulted.
const KEY_ESC: u32 = 1;

impl App {
    /// Steps back from what has the keyboard: the innermost submenu, then the menu.
    fn escape(&mut self) {
        if self.calendar.is_open() {
            self.close_calendar();
        } else {
            self.menu_escape();
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for App {
    fn event(
        app: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The keymap's file is closed by dropping the event.
        if let wl_keyboard::Event::Key {
            key,
            state: WEnum::Value(wl_keyboard::KeyState::Pressed),
            ..
        } = event
        {
            if key == KEY_ESC {
                app.escape();
            } else {
                app.calendar_key(key);
            }
        }
    }
}
