//! A virtual keyboard for the headless rig, which sends keys by their evdev codes, as a real one
//! does; `wlrctl keyboard type` cannot press Escape. Never run it on a live session.
//!
//! ```text
//! vkeyboard esc | key CODE | down CODE | up CODE | mods MASK | type WORD | sleep MS ...
//! ```
//!
//! `mods` sets the held modifiers, which a virtual keyboard has to say itself: 1 is Shift, 4
//! Control, 128 AltGr. `type` presses the keys that give the letters of `WORD` in the US layout.
//! `VKEYBOARD_LAYOUT` names another layout, such as `de`; `VKEYBOARD_VARIANT` its variant.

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

fn keymap() -> String {
    let layout = std::env::var("VKEYBOARD_LAYOUT").unwrap_or_else(|_| "us".to_owned());
    let variant = std::env::var("VKEYBOARD_VARIANT")
        .map(|v| format!("({v})"))
        .unwrap_or_default();
    format!(
        "xkb_keymap {{\n\
         xkb_keycodes {{ include \"evdev+aliases(qwerty)\" }};\n\
         xkb_types {{ include \"complete\" }};\n\
         xkb_compatibility {{ include \"complete\" }};\n\
         xkb_symbols {{ include \"pc+{layout}{variant}+inet(evdev)\" }};\n\
         }};\n\0"
    )
}

/// The evdev code of the key of `letter` in the US layout.
fn code_of(letter: char) -> Option<u32> {
    let rows = [(16, "qwertyuiop"), (30, "asdfghjkl"), (44, "zxcvbnm")];
    if letter == ' ' {
        return Some(57);
    }
    rows.iter()
        .find_map(|(first, row)| Some(first + row.find(letter)? as u32))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let handle = queue.handle();
    let manager: ZwpVirtualKeyboardManagerV1 = globals.bind(&handle, 1..=1, ())?;
    let seat: wl_seat::WlSeat = globals.bind(&handle, 1..=8, ())?;
    let keyboard = manager.create_virtual_keyboard(&seat, &handle, ());

    let file = rustix::fs::memfd_create("keymap", rustix::fs::MemfdFlags::CLOEXEC)?;
    let mut file = std::fs::File::from(file);
    let keymap = keymap();
    file.write_all(keymap.as_bytes())?;
    file.rewind()?;
    // 1 is the format `xkb_v1`.
    keyboard.keymap(1, file.as_fd(), keymap.len() as u32);
    // The seat may only now have a keyboard: give other clients time to ask for it.
    queue.roundtrip(&mut State)?;
    std::thread::sleep(Duration::from_millis(300));

    let mut args = std::env::args().skip(1);
    let mut time = 0;
    let mut send = |key: u32, pressed: u32| {
        time += 10;
        keyboard.key(time, key, pressed);
    };
    while let Some(command) = args.next() {
        let mut argument = || args.next().ok_or("an argument is missing");
        match command.as_str() {
            "esc" => {
                send(1, 1);
                send(1, 0);
            }
            "key" => {
                let code = argument()?.parse()?;
                send(code, 1);
                send(code, 0);
            }
            "down" => send(argument()?.parse()?, 1),
            "up" => send(argument()?.parse()?, 0),
            "mods" => keyboard.modifiers(argument()?.parse()?, 0, 0, 0),
            "type" => {
                for letter in argument()?.chars() {
                    let code = code_of(letter).ok_or("not a letter")?;
                    send(code, 1);
                    send(code, 0);
                    queue.roundtrip(&mut State)?;
                    std::thread::sleep(Duration::from_millis(30));
                }
            }
            "sleep" => {
                std::thread::sleep(Duration::from_millis(argument()?.parse()?));
                continue;
            }
            other => return Err(format!("unknown command: {other}").into()),
        }
        queue.roundtrip(&mut State)?;
        std::thread::sleep(Duration::from_millis(100));
    }
    queue.roundtrip(&mut State)?;
    Ok(())
}
