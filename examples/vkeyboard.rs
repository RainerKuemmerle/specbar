//! A virtual keyboard for the headless rig, which sends keys by their evdev codes, as a real one
//! does; `wlrctl keyboard type` cannot press Escape. Never run it on a live session.
//!
//! ```text
//! vkeyboard esc | key CODE | sleep MS ...
//! ```

use std::io::{Seek, Write};
use std::os::fd::AsFd;
use std::time::Duration;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ZwpVirtualKeyboardManagerV1);
delegate_noop!(State: ZwpVirtualKeyboardV1);

const KEYMAP: &str = "xkb_keymap {\n\
    xkb_keycodes { include \"evdev+aliases(qwerty)\" };\n\
    xkb_types { include \"complete\" };\n\
    xkb_compatibility { include \"complete\" };\n\
    xkb_symbols { include \"pc+us+inet(evdev)\" };\n\
};\n\0";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let handle = queue.handle();
    let manager: ZwpVirtualKeyboardManagerV1 = globals.bind(&handle, 1..=1, ())?;
    let seat: wl_seat::WlSeat = globals.bind(&handle, 1..=8, ())?;
    let keyboard = manager.create_virtual_keyboard(&seat, &handle, ());

    let file = rustix::fs::memfd_create("keymap", rustix::fs::MemfdFlags::CLOEXEC)?;
    let mut file = std::fs::File::from(file);
    file.write_all(KEYMAP.as_bytes())?;
    file.rewind()?;
    // 1 is the format `xkb_v1`.
    keyboard.keymap(1, file.as_fd(), KEYMAP.len() as u32);
    // The seat may only now have a keyboard: give other clients time to ask for it.
    queue.roundtrip(&mut State)?;
    std::thread::sleep(Duration::from_millis(300));

    let mut args = std::env::args().skip(1);
    let mut time = 0;
    while let Some(command) = args.next() {
        let mut number = || -> Result<u32, Box<dyn std::error::Error>> {
            Ok(args.next().ok_or("a number is missing")?.parse()?)
        };
        let code = match command.as_str() {
            "esc" => 1,
            "key" => number()?,
            "sleep" => {
                std::thread::sleep(Duration::from_millis(number()?.into()));
                continue;
            }
            other => return Err(format!("unknown command: {other}").into()),
        };
        for pressed in [1, 0] {
            time += 10;
            keyboard.key(time, code, pressed);
        }
        queue.roundtrip(&mut State)?;
        std::thread::sleep(Duration::from_millis(100));
    }
    queue.roundtrip(&mut State)?;
    Ok(())
}
