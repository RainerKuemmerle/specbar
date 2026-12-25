//! A virtual pointer for the headless rig, which can hold a button down, unlike `wlrctl`.
//! Never run it on a live session.
//!
//! ```text
//! vpointer move X Y | down | up | right-down | right-up | middle-down | middle-up
//!          | scroll-up | scroll-down | notch-up | notch-down | swipe AMOUNT | sleep MS ...
//! ```
//!
//! `scroll-*` moves the wheel axis by one notch's distance, `notch-*` also says that it is one
//! notch, and `swipe` moves it by AMOUNT as a finger on a touchpad does.
//!
//! Positions are in the output layout, taken to be 1280x800 unless `SPECBAR_LAYOUT=WxH` says
//! otherwise.

use std::time::Duration;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_pointer::{Axis, AxisSource, ButtonState};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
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

delegate_noop!(State: ZwlrVirtualPointerManagerV1);
delegate_noop!(State: ZwlrVirtualPointerV1);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let layout = std::env::var("SPECBAR_LAYOUT").unwrap_or_else(|_| "1280x800".to_owned());
    let (width, height) = layout.split_once('x').ok_or("SPECBAR_LAYOUT is not WxH")?;
    let (width, height): (u32, u32) = (width.parse()?, height.parse()?);

    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&queue.handle(), 1..=2, ())?;
    let pointer = manager.create_virtual_pointer(None, &queue.handle(), ());

    // The seat may only now have a pointer: give other clients time to ask for it.
    queue.roundtrip(&mut State)?;
    std::thread::sleep(Duration::from_millis(100));

    let mut args = std::env::args().skip(1);
    let number = |args: &mut dyn Iterator<Item = String>| -> Result<u32, String> {
        let arg = args.next().ok_or("a number is missing")?;
        arg.parse().map_err(|_| format!("not a number: {arg}"))
    };
    while let Some(command) = args.next() {
        // As a compositor stamps events: the bar tells wheel gestures apart by it, also across
        // runs of this.
        let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        let time = (now.tv_sec * 1000 + i64::from(now.tv_nsec) / 1_000_000) as u32;
        match command.as_str() {
            "move" => {
                let (x, y) = (number(&mut args)?, number(&mut args)?);
                pointer.motion_absolute(time, x, y, width, height);
            }
            "down" => pointer.button(time, 0x110, ButtonState::Pressed),
            "up" => pointer.button(time, 0x110, ButtonState::Released),
            "right-down" => pointer.button(time, 0x111, ButtonState::Pressed),
            "right-up" => pointer.button(time, 0x111, ButtonState::Released),
            "middle-down" => pointer.button(time, 0x112, ButtonState::Pressed),
            "middle-up" => pointer.button(time, 0x112, ButtonState::Released),
            "notch-up" => pointer.axis_discrete(time, Axis::VerticalScroll, -15.0, -1),
            "notch-down" => pointer.axis_discrete(time, Axis::VerticalScroll, 15.0, 1),
            "swipe" => {
                let amount = args.next().ok_or("a number is missing")?.parse::<f64>()?;
                pointer.axis_source(AxisSource::Finger);
                pointer.axis(time, Axis::VerticalScroll, amount);
            }
            "scroll-up" => pointer.axis(time, Axis::VerticalScroll, -15.0),
            "scroll-down" => pointer.axis(time, Axis::VerticalScroll, 15.0),
            "sleep" => {
                std::thread::sleep(Duration::from_millis(number(&mut args)?.into()));
                continue;
            }
            other => return Err(format!("unknown command: {other}").into()),
        }
        pointer.frame();
        queue.roundtrip(&mut State)?;
        // For the bar to act on each event before the next.
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}
