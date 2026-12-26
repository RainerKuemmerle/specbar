//! The battery against a bus of its own with a made-up UPower, and the commands of a running bar.

#[path = "common/bus.rs"]
mod bus;
mod common;
#[path = "common/upower.rs"]
mod upower;

use std::cell::RefCell;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::mpsc;
use std::task::Poll;
use std::time::{Duration, Instant};

use bus::Bus;
use common::session::{Popups, REGISTRY, Session};
use common::{Fake, global};
use specbar::battery::{Battery, Snapshot, Status, Timing};
use specbar::i18n::Words;
use upower::UPower;
use zruntime::SharedRuntime;

fn timing() -> Timing {
    Timing {
        call: Duration::from_millis(500),
        first: Duration::from_millis(50),
        longest: Duration::from_millis(200),
        settled: Duration::from_secs(10),
        reread: Duration::from_millis(10),
    }
}

/// Polls the battery and the fake UPower while `test` runs.
async fn drive<T>(battery: &RefCell<Battery>, upower: &UPower, test: impl Future<Output = T>) -> T {
    let mut test = pin!(test);
    let mut serve = pin!(upower.serve());
    poll_fn(|cx| {
        let _ = serve.as_mut().poll(cx);
        let mut battery = battery.borrow_mut();
        while battery.poll(cx).is_ready() {
            battery.take_changed();
        }
        drop(battery);
        test.as_mut().poll(cx)
    })
    .await
}

/// Waits until the snapshot is as `done` wants it.
async fn wait(what: &str, battery: &RefCell<Battery>, done: impl Fn(Option<&Snapshot>) -> bool) {
    let runtime = SharedRuntime::current().unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let snapshot = battery.borrow().snapshot();
        if done(snapshot.as_ref()) {
            return;
        }
        assert!(Instant::now() < deadline, "no {what}: {snapshot:?}");
        runtime.sleep(Duration::from_millis(5)).await;
    }
}

fn percent(snapshot: Option<&Snapshot>) -> Option<u8> {
    Some(snapshot?.reading()?.percent)
}

#[test]
fn follows_upower_through_changes_nonsense_and_absence() {
    let Some(mut bus) = Bus::new() else {
        return;
    };
    zruntime::block_on(async {
        let upower = UPower::new(&bus.address()).await.unwrap();
        let runtime = SharedRuntime::current().unwrap();
        // Not there yet when the bar starts.
        let battery = RefCell::new(Battery::new(&runtime, bus.address(), timing()));
        let say = async |line: &str| upower.command(line).await.unwrap();
        drive(&battery, &upower, async {
            say("set BAT0 percentage=80").await;
            say("set mouse percentage=3").await;
            say("ac off").await;
            upower.appear().await.unwrap();
            wait("battery", &battery, |s| percent(s) == Some(80)).await;
            let now = battery.borrow().snapshot().unwrap();
            assert_eq!(now.batteries.len(), 1, "the mouse is not ours");
            assert!(now.on_battery);

            say("set BAT0 percentage=9 empty=600").await;
            wait("change", &battery, |s| percent(s) == Some(9)).await;
            say("set BAT0 state=1").await;
            say("ac on").await;
            wait("charging", &battery, |s| {
                s.is_some_and(|s| {
                    !s.on_battery && s.reading().is_some_and(|r| r.status == Status::Charging)
                })
            })
            .await;

            // Two of them are one.
            say("set BAT1 percentage=31 state=1").await;
            wait("two", &battery, |s| percent(s) == Some(20)).await;
            say("remove BAT1").await;
            wait("one", &battery, |s| percent(s) == Some(9)).await;

            // Nonsense: values out of range, not numbers, of other types.
            say("noise").await;
            say("set BAT0 percentage=1e300 state=999 empty=-1 full=9223372036854775807").await;
            wait("clamped", &battery, |s| percent(s) == Some(100)).await;
            let reading = battery.borrow().snapshot().unwrap().reading().unwrap();
            assert_eq!(reading.minutes, None);
            say("set BAT0 percentage=NaN").await;
            wait("no number", &battery, |s| {
                s.is_some_and(|s| s.batteries.is_empty())
            })
            .await;
            say("set BAT0 percentage=40").await;
            wait("back", &battery, |s| percent(s) == Some(40)).await;
            say("set BAT0 percentage=wrong").await;
            wait("wrong type", &battery, |s| {
                s.is_some_and(|s| s.batteries.is_empty())
            })
            .await;
            say("set BAT0 percentage=41").await;
            wait("back", &battery, |s| percent(s) == Some(41)).await;

            // It stops answering, then answers again.
            say("hang on").await;
            say("set BAT0 percentage=42").await;
            wait("hidden", &battery, |s| s.is_none()).await;
            say("hang off").await;
            wait("answer", &battery, |s| percent(s) == Some(42)).await;

            // It leaves and returns.
            say("vanish").await;
            wait("gone", &battery, |s| s.is_none()).await;
            say("appear").await;
            wait("return", &battery, |s| percent(s) == Some(42)).await;
        })
        .await;

        // The bus itself goes.
        bus.stop();
        let mut idle = pin!(async {
            wait("no bus", &battery, |s| s.is_none()).await;
            runtime.sleep(Duration::from_millis(300)).await;
        });
        poll_fn(|cx| {
            while battery.borrow_mut().poll(cx).is_ready() {
                battery.borrow_mut().take_changed();
            }
            idle.as_mut().poll(cx)
        })
        .await;
    });
}

/// The words of the file, once it has `count` of them; no more come.
fn words(file: &std::path::Path, count: usize) -> Vec<String> {
    let read = || -> Vec<String> {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        text.split_whitespace().map(str::to_owned).collect()
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while read().len() < count {
        assert!(Instant::now() < deadline, "only {:?}", read());
        std::thread::sleep(Duration::from_millis(10));
    }
    read()
}

#[test]
fn a_running_bar_runs_each_command_once_for_all_monitors() {
    let Some(bus) = Bus::new() else {
        return;
    };
    let mut fake = Fake::new();
    fake.set_env("DBUS_SYSTEM_BUS_ADDRESS", &bus.address());
    fake.set_env("PATH", "/usr/bin:/bin");
    let log = fake.file("commands");
    let command = |word: &str| format!("'echo {word} >> {}'", log.display());
    let config = format!(
        "[panel]\nitems = [\"battery\"]\n[battery]\nlow_command = {}\n\
         ac_connected_command = {}\nac_disconnected_command = {}\n",
        command("low"),
        command("on"),
        command("off"),
    );
    let (lines, commands) = mpsc::channel::<String>();
    let address = bus.address();
    let service = std::thread::spawn(move || {
        zruntime::block_on(async {
            let upower = UPower::new(&address).await.unwrap();
            upower.command("set BAT0 percentage=8").await.unwrap();
            upower.command("ac off").await.unwrap();
            upower.appear().await.unwrap();
            let runtime = SharedRuntime::current().unwrap();
            let mut serve = pin!(upower.serve());
            let mut told = pin!(async {
                loop {
                    match commands.try_recv() {
                        Ok(line) => upower.command(&line).await.unwrap(),
                        Err(mpsc::TryRecvError::Disconnected) => break,
                        Err(_) => runtime.sleep(Duration::from_millis(5)).await,
                    }
                }
            });
            poll_fn(|cx| {
                if told.as_mut().poll(cx).is_ready() {
                    return Poll::Ready(());
                }
                let _ = serve.as_mut().poll(cx);
                Poll::Pending
            })
            .await;
        });
    });
    let mut session = Session::start_all(
        false,
        false,
        None,
        fake,
        Popups {
            config: &config,
            version: None,
        },
    );
    // A second monitor.
    global(&mut session.peer, REGISTRY, 100, "wl_output", 4);
    let say = |line: &str| lines.send(line.to_owned()).unwrap();
    // Low at the start: warned, and nothing said about mains.
    assert_eq!(words(&log, 1), ["low"]);
    say("set BAT0 percentage=7");
    say("set BAT0 state=1");
    say("ac on");
    assert_eq!(words(&log, 2), ["low", "on"]);
    say("set BAT0 state=2");
    say("ac off");
    let all = words(&log, 4);
    let mut last = all[2..].to_vec();
    last.sort();
    assert_eq!(last, ["low", "off"]);
    // UPower going and coming back says nothing. The bar's drawing shows that it has seen each.
    session.drain();
    let surface = session.surface;
    say("vanish");
    session.until(surface, 6);
    session.drain();
    say("appear");
    session.until(surface, 6);
    say("set BAT0 percentage=6");
    // Something that does run, to know that the above has been handled.
    say("ac on");
    let all = words(&log, 5);
    assert_eq!(all[4], "on", "{all:?}");
    session.drain();
    assert_eq!(words(&log, 5).len(), 5);
    drop(lines);
    service.join().unwrap();
    session.end();
}

#[test]
fn several_batteries_have_lines_in_the_order_of_their_paths() {
    let Some(bus) = Bus::new() else {
        return;
    };
    zruntime::block_on(async {
        let upower = UPower::new(&bus.address()).await.unwrap();
        let runtime = SharedRuntime::current().unwrap();
        let battery = RefCell::new(Battery::new(&runtime, bus.address(), timing()));
        let say = async |line: &str| upower.command(line).await.unwrap();
        let shows = async |want: &str| {
            wait(want, &battery, |s| {
                s.and_then(|s| s.tooltip(&Words::english())).as_deref() == Some(want)
            })
            .await;
        };
        drive(&battery, &upower, async {
            // The second by path comes first.
            say("set BAT1 percentage=20 state=2 energy=4 energy_full=20").await;
            say("set keyboard percentage=3 type=6 supply=0").await;
            say("set mouse percentage=4").await;
            say("set headset percentage=5 type=17 supply=0").await;
            say("ac off").await;
            upower.appear().await.unwrap();
            shows("Battery 20%\nDischarging").await;
            // By capacity: 4 + 54 of 80 Wh.
            say("set BAT0 percentage=90 state=6 energy=54 energy_full=60").await;
            shows(
                "Battery 73%\nDischarging\nBattery 1: 90%, not in use\n\
                 Battery 2: 20%, discharging",
            )
            .await;
            // A capacity that is not known: the plain mean.
            say("set BAT0 energy_full=0").await;
            shows(
                "Battery 55%\nDischarging\nBattery 1: 90%, not in use\n\
                 Battery 2: 20%, discharging",
            )
            .await;
            // Unplugged from the machine, and back.
            say("set BAT0 present=0").await;
            shows("Battery 20%\nDischarging").await;
            say("set BAT0 present=1 state=4 percentage=100").await;
            shows(
                "Battery 60%\nDischarging\nBattery 1: 100%, fully charged\n\
                 Battery 2: 20%, discharging",
            )
            .await;
            say("ac on").await;
            say("set BAT1 state=1").await;
            shows(
                "Battery 60%\nCharging\nBattery 1: 100%, fully charged\n\
                 Battery 2: 20%, charging",
            )
            .await;
            say("remove BAT0").await;
            shows("Battery 20%\nCharging").await;
        })
        .await;
    });
}

#[test]
fn a_running_bar_takes_up_and_drops_its_own_battery() {
    let Some(bus) = Bus::new() else {
        return;
    };
    let mut fake = Fake::new();
    fake.set_env("DBUS_SYSTEM_BUS_ADDRESS", &bus.address());
    fake.set_env("PATH", "/usr/bin:/bin");
    let log = fake.file("commands");
    // The warning, at once, tells that the bar has the battery.
    let low = format!("'echo low >> {}'", log.display());
    let config = |icons: &str| {
        format!(
            "[panel]\nitems = [\"battery\"]\n[battery]\nicons = {icons}\nlow = 50\n\
             low_command = {low}\nac_connected_command = \"\"\nac_disconnected_command = \"\"\n"
        )
    };
    let (stop, stopped) = mpsc::channel::<()>();
    let address = bus.address();
    let service = std::thread::spawn(move || {
        zruntime::block_on(async {
            let upower = UPower::new(&address).await.unwrap();
            upower.command("set BAT0 percentage=40").await.unwrap();
            upower.appear().await.unwrap();
            let runtime = SharedRuntime::current().unwrap();
            let mut serve = pin!(upower.serve());
            let mut over = pin!(async {
                while stopped.try_recv() != Err(mpsc::TryRecvError::Disconnected) {
                    runtime.sleep(Duration::from_millis(5)).await;
                }
            });
            poll_fn(|cx| {
                let _ = serve.as_mut().poll(cx);
                over.as_mut().poll(cx)
            })
            .await;
        });
    });
    let mut session = Session::start_all(
        false,
        false,
        None,
        fake,
        Popups {
            config: &config("[]"),
            version: None,
        },
    );
    let surface = session.surface;
    assert_eq!(words(&log, 1), ["low"]);
    session.drain();
    // A glyph every font has, then the drawing again: each is a new picture.
    for icons in [
        "[\"A\"]",
        "[]",
        // The drawing on its side, and upright again.
        "[]\norientation = \"horizontal\"",
        "[]\norientation = \"vertical\"",
    ] {
        session.save(&config(icons));
        session.until(surface, 6);
        session.drain();
    }
    drop(stop);
    service.join().unwrap();
    session.end();
}
