//! The backlight: a made-up directory in place of `/sys/class/backlight` and a made-up logind on a
//! bus of the test's own. The machine's backlight and logind are never touched.

#[path = "common/backlight.rs"]
mod backlight;
#[path = "common/bus.rs"]
mod bus;
mod common;

use std::cell::RefCell;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::time::{Duration, Instant};

use backlight::{Sys, logind};
use bus::Bus;
use common::Fake;
use common::session::{Popups, Session};
use specbar::brightness::Backlight;
use zbus::connection;
use zruntime::SharedRuntime;

/// Polls the backlight until it says `percent`.
async fn wait(backlight: &RefCell<Backlight>, percent: u32) {
    let runtime = SharedRuntime::current().unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while backlight.borrow().percent() != Some(percent) {
        let got = backlight.borrow().percent();
        assert!(Instant::now() < until, "{got:?}, not {percent}");
        runtime.sleep(Duration::from_millis(5)).await;
    }
}

/// Polls the backlight and the fake logind while `test` runs.
async fn drive(
    backlight: &RefCell<Backlight>,
    serve: impl Future<Output = ()>,
    test: impl Future<Output = ()>,
) {
    let mut serve = pin!(serve);
    let mut test = pin!(test);
    let mut serving = true;
    poll_fn(|cx| {
        serving = serving && serve.as_mut().poll(cx).is_pending();
        while backlight.borrow_mut().poll(cx).is_ready() {}
        let done = test.as_mut().poll(cx);
        // What the test has asked for is sent at once.
        while backlight.borrow_mut().poll(cx).is_ready() {}
        done
    })
    .await;
}

fn run(
    name: &str,
    refuse: bool,
    test: impl AsyncFnOnce(&Sys, &RefCell<Backlight>, &RefCell<Vec<u32>>),
) {
    let Some(bus) = Bus::new() else {
        return;
    };
    let sys = Sys::new(name);
    sys.device("acpi_video0", "firmware", 50, 100);
    sys.device("raw0", "raw", 1, 7);
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        let service = connection::Builder::address(bus.address().as_str())
            .build()
            .await
            .unwrap();
        service
            .request_name("org.freedesktop.login1")
            .await
            .unwrap();
        let backlight = RefCell::new(Backlight::new(&runtime, &sys.0, "", bus.address()));
        let asked = RefCell::new(Vec::new());
        drive(
            &backlight,
            logind(&service, &sys, &asked, refuse),
            test(&sys, &backlight, &asked),
        )
        .await;
    });
}

#[test]
fn it_follows_changes_and_sets_through_logind_never_to_black() {
    run("brightness", false, async |sys, backlight, asked| {
        // The firmware's device is preferred.
        assert_eq!(backlight.borrow().name(), Some("acpi_video0"));
        assert_eq!(backlight.borrow().percent(), Some(50));
        // A hotkey's change is seen.
        sys.set("acpi_video0", 80);
        wait(backlight, 80).await;

        backlight.borrow_mut().scroll(-1, 5, 5);
        // Shown before logind has answered.
        assert_eq!(backlight.borrow().percent(), Some(85));
        // More notches than calls.
        for _ in 0..30 {
            backlight.borrow_mut().scroll(1, 5, 5);
        }
        assert_eq!(backlight.borrow().percent(), Some(5));
        let runtime = SharedRuntime::current().unwrap();
        runtime.sleep(Duration::from_millis(300)).await;
        wait(backlight, 5).await;
        let asked = asked.borrow();
        assert_eq!(asked.last(), Some(&5));
        assert!(asked.len() <= 3, "{asked:?}");
    });
}

#[test]
fn a_refusal_shows_what_is_there() {
    run("refused", true, async |_, backlight, asked| {
        backlight.borrow_mut().scroll(1, 5, 5);
        wait(backlight, 50).await;
        let runtime = SharedRuntime::current().unwrap();
        runtime.sleep(Duration::from_millis(200)).await;
        assert_eq!(asked.borrow().len(), 1);
        assert_eq!(backlight.borrow().percent(), Some(50));
    });
}

#[test]
fn without_a_backlight_there_is_nothing() {
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        let sys = Sys::new("none");
        let none = Backlight::new(&runtime, &sys.0, "", String::new());
        assert_eq!(none.percent(), None);
        sys.device("a", "raw", 1, 2);
        let other = Backlight::new(&runtime, &sys.0, "b", String::new());
        assert_eq!(other.percent(), None);
    });
}

/// The wheel over the running bar's item reaches logind.
#[test]
fn the_wheel_over_the_bar_sets_the_brightness() {
    let Some(bus) = Bus::new() else {
        return;
    };
    let sys = Sys::new("wheel");
    sys.device("made_up", "raw", 500, 1000);
    let dir = sys.0.clone();
    let address = bus.address();
    let (named, ready) = std::sync::mpsc::channel();
    let service = std::thread::spawn({
        let (dir, address) = (dir.clone(), address.clone());
        move || {
            // Its own handle on the directory, which must not remove it.
            let sys = std::mem::ManuallyDrop::new(Sys(dir));
            zruntime::block_on(async {
                let service = connection::Builder::address(address.as_str())
                    .build()
                    .await
                    .unwrap();
                service
                    .request_name("org.freedesktop.login1")
                    .await
                    .unwrap();
                named.send(()).unwrap();
                logind(&service, &sys, &RefCell::default(), false).await;
            });
        }
    });
    ready.recv().unwrap();

    let mut fake = Fake::new();
    fake.set_env("DBUS_SYSTEM_BUS_ADDRESS", &address);
    fake.set_env("SPECBAR_BACKLIGHT_DIR", dir.to_str().unwrap());
    let popups = Popups {
        config: "[panel]\nitems = [\"brightness\"]\n",
        version: None,
    };
    let mut session = Session::start_all(false, false, None, fake, popups);
    // Two notches up.
    session.wheel_at(5, -2);
    let until = Instant::now() + Duration::from_secs(10);
    let file = dir.join("made_up/brightness");
    while std::fs::read_to_string(&file).unwrap().trim() != "600" {
        assert!(Instant::now() < until, "not set");
        std::thread::sleep(Duration::from_millis(10));
    }
    session.end();
    drop(bus);
    service.join().unwrap();
}
