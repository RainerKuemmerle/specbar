//! The tray against a real bus of its own: a `dbus-daemon` that only these tests talk to, with
//! items that behave and items that do not. Without `dbus-daemon` the tests say so and pass; CI
//! has it.

#[path = "common/item.rs"]
mod item;

use std::cell::RefCell;
use std::future::{Future, poll_fn};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::pin::pin;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use item::{App, MENU_PATH, PATH, Spec, WATCHER, WATCHER_PATH, square};
use specbar::tray::{self, MenuEvent, Notice, Status, Timing, Tray};
use zbus::object_server::SignalEmitter;
use zbus::{Connection, connection, interface};
use zruntime::SharedRuntime;

struct Bus {
    dir: PathBuf,
    daemon: Child,
}

impl Bus {
    fn new() -> Option<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "specbar-tray-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).unwrap();
        let config = format!(
            "<busconfig><type>session</type><listen>unix:path={}/bus</listen>\
             <auth>EXTERNAL</auth><policy context=\"default\"><allow send_destination=\"*\"/>\
             <allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>",
            dir.display()
        );
        std::fs::write(dir.join("bus.conf"), config).unwrap();
        match Self::daemon(&dir) {
            Some(daemon) => Some(Self { dir, daemon }),
            None => {
                // Not a print: those of a passing test are not shown.
                let _ = writeln!(
                    std::io::stderr(),
                    "SKIPPED: no dbus-daemon, the tray is not tested against a bus"
                );
                let _ = std::fs::remove_dir_all(dir);
                None
            }
        }
    }

    fn daemon(dir: &std::path::Path) -> Option<Child> {
        let _ = std::fs::remove_file(dir.join("bus"));
        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}/bus.conf", dir.display()))
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut line = String::new();
        BufReader::new(daemon.stdout.take()?)
            .read_line(&mut line)
            .ok()?;
        assert!(line.starts_with("unix:"), "dbus-daemon did not start");
        Some(daemon)
    }

    fn address(&self) -> String {
        format!("unix:path={}/bus", self.dir.display())
    }

    fn stop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }

    fn start(&mut self) {
        self.daemon = Self::daemon(&self.dir).unwrap();
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        self.stop();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn timing() -> Timing {
    Timing {
        call: Duration::from_millis(500),
        first: Duration::from_millis(50),
        longest: Duration::from_millis(200),
        settled: Duration::from_secs(10),
        menu: Duration::from_millis(400),
        reread: Duration::from_millis(10),
    }
}

fn tray(bus: &Bus) -> RefCell<Tray> {
    let runtime = SharedRuntime::current().unwrap();
    RefCell::new(Tray::new(&runtime, Some(bus.address()), timing()))
}

/// Serves the trays while `test` runs.
async fn drive<T>(trays: &[&RefCell<Tray>], test: impl Future<Output = T>) -> T {
    let mut test = pin!(test);
    poll_fn(|cx| {
        for tray in trays {
            let mut tray = tray.borrow_mut();
            while tray.poll(cx).is_ready() {
                if !tray.take_changed() {
                    break;
                }
            }
        }
        test.as_mut().poll(cx)
    })
    .await
}

async fn sleep(millis: u64) {
    let runtime = SharedRuntime::current().unwrap();
    runtime.sleep(Duration::from_millis(millis)).await;
}

async fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        sleep(10).await;
    }
}

fn titles(tray: &RefCell<Tray>) -> Vec<String> {
    let items = tray.borrow().items();
    items.into_iter().map(|i| i.props.title).collect()
}

async fn titled(tray: &RefCell<Tray>, expected: &[&str]) {
    wait(&format!("{expected:?}"), || titles(tray) == expected).await;
}

fn spec(title: &str) -> Spec {
    Spec {
        title: title.into(),
        ..Spec::default()
    }
}

async fn client(bus: &Bus) -> Connection {
    connection::Builder::address(bus.address().as_str())
        .build()
        .await
        .unwrap()
}

async fn owner(connection: &Connection, name: &str) -> Option<String> {
    let reply = connection
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetNameOwner",
            &name,
        )
        .await
        .ok()?;
    reply.body().deserialize().ok()
}

/// Until the tray has the watcher's name.
async fn ready(tray: &RefCell<Tray>) {
    wait("the tray", || tray.borrow().present()).await;
}

#[test]
fn every_way_to_register_and_updates() {
    let Some(bus) = Bus::new() else { return };
    zruntime::block_on(async {
        let tray = tray(&bus);
        drive(&[&tray], async {
            ready(&tray).await;
            let address = bus.address();
            // by unique name, by path and by a well-known name
            let zed = App::new(&address, item::PATH, spec("zed")).await.unwrap();
            zed.register(&zed.unique()).await.unwrap();
            let beta = App::new(&address, "/org/ayatana/NotificationItem/x", spec("Beta"))
                .await
                .unwrap();
            beta.register("/org/ayatana/NotificationItem/x")
                .await
                .unwrap();
            let alpha = App::new(&address, item::PATH, spec("alpha")).await.unwrap();
            let name = "org.kde.StatusNotifierItem-1-1";
            alpha.connection.request_name(name).await.unwrap();
            alpha.register(name).await.unwrap();
            titled(&tray, &["alpha", "Beta", "zed"]).await;

            // twice, also under its other name, is once
            alpha.register(&alpha.unique()).await.unwrap();
            zed.register(item::PATH).await.unwrap();
            sleep(100).await;
            assert_eq!(titles(&tray), ["alpha", "Beta", "zed"]);
            let observer = client(&bus).await;
            let reply = observer
                .call_method(
                    Some(WATCHER),
                    WATCHER_PATH,
                    Some("org.freedesktop.DBus.Properties"),
                    "Get",
                    &(WATCHER, "RegisteredStatusNotifierItems"),
                )
                .await
                .unwrap();
            let listed: zbus::wire::OwnedVariant = reply.body().deserialize().unwrap();
            assert_eq!(Vec::<String>::try_from(listed).unwrap().len(), 3);

            // a signal without PropertiesChanged, and the other way round
            zed.change(|s| s.title = "Aaa".into());
            zed.signal("NewTitle").await.unwrap();
            titled(&tray, &["Aaa", "alpha", "Beta"]).await;
            beta.change(|s| s.title = "new".into());
            let interface = beta
                .connection
                .object_server()
                .interface::<_, item::Item>(beta.path.as_str())
                .await
                .unwrap();
            interface
                .get()
                .await
                .title_changed(interface.signal_emitter())
                .await
                .unwrap();
            titled(&tray, &["Aaa", "alpha", "new"]).await;

            zed.change(|s| s.status = "Passive".into());
            zed.signal("NewStatus").await.unwrap();
            titled(&tray, &["alpha", "new"]).await;
            zed.change(|s| s.status = "NeedsAttention".into());
            zed.signal("NewStatus").await.unwrap();
            titled(&tray, &["Aaa", "alpha", "new"]).await;
            assert_eq!(
                tray.borrow().items()[0].props.status,
                Status::NeedsAttention
            );

            // an exit, a crash (the connection just goes) and a released name
            zed.connection.close().await.unwrap();
            titled(&tray, &["alpha", "new"]).await;
            // the handle holds the connection too
            drop(interface);
            drop(beta);
            titled(&tray, &["alpha"]).await;
            alpha.connection.release_name(name).await.unwrap();
            titled(&tray, &[]).await;
        })
        .await;
    });
}

/// Wrong types, one property at a time.
struct Odd;

#[interface(name = "org.kde.StatusNotifierItem")]
impl Odd {
    #[zbus(property)]
    fn id(&self) -> String {
        "odd".into()
    }

    #[zbus(property)]
    fn title(&self) -> i32 {
        7
    }

    #[zbus(property)]
    fn status(&self) -> String {
        "Active".into()
    }

    #[zbus(property)]
    fn icon_name(&self) -> String {
        "odd-icon".into()
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> String {
        "not pixels".into()
    }
}

#[test]
fn hostile_items_do_no_harm() {
    let Some(bus) = Bus::new() else { return };
    zruntime::block_on(async {
        let tray = tray(&bus);
        drive(&[&tray], async {
            ready(&tray).await;
            let address = bus.address();
            let hung = Spec {
                hang: true,
                ..spec("hung")
            };
            let hung = App::new(&address, item::PATH, hung).await.unwrap();
            hung.register(item::PATH).await.unwrap();
            let bogus = Spec {
                title: "b".repeat(1 << 20),
                pixmaps: vec![
                    (-1, 5, vec![0; 20]),
                    (1000, 1000, vec![0; 4]),
                    (i32::MAX, i32::MAX, Vec::new()),
                    square(2, [255, 1, 2, 3]),
                ],
                menu: "/menu".into(),
                ..Spec::default()
            };
            let bogus = App::new(&address, item::PATH, bogus).await.unwrap();
            let asked = Instant::now();
            bogus.register(item::PATH).await.unwrap();
            wait("the bogus item", || !titles(&tray).is_empty()).await;
            assert!(asked.elapsed() < timing().call, "held up by the hung one");
            let items = tray.borrow().items();
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].props.title.len(), 256);
            assert_eq!(items[0].props.menu, "/menu");
            assert_eq!(items[0].props.icon.images.len(), 1);

            let odd = connection::Builder::address(address.as_str())
                .serve_at(item::PATH, Odd)
                .build()
                .await
                .unwrap();
            odd.call_method(
                Some(WATCHER),
                WATCHER_PATH,
                Some(WATCHER),
                "RegisterStatusNotifierItem",
                &item::PATH,
            )
            .await
            .unwrap();
            wait("the odd item", || tray.borrow().items().len() == 2).await;
            let items = tray.borrow().items();
            let odd_item = items.iter().find(|i| i.props.id == "odd").unwrap();
            assert_eq!(odd_item.props.title, "");
            assert_eq!(odd_item.props.icon.name, "odd-icon");

            // no such thing
            for service in ["nonsense", "org.example.NotThere", ":1.999999"] {
                drop(bogus.register(service).await);
            }
            bogus.register("/nothing/here").await.unwrap();
            // a flood of signals
            for _ in 0..2000 {
                bogus.signal("NewIcon").await.unwrap();
            }
            // and of items
            let many = App::new(&address, item::PATH, spec("many")).await.unwrap();
            for n in 0..100 {
                many.connection
                    .object_server()
                    .at(
                        format!("/item/{n}"),
                        item::Item {
                            spec: many.spec.clone(),
                            log: many.log.clone(),
                        },
                    )
                    .await
                    .unwrap();
                many.register(&format!("/item/{n}")).await.unwrap();
            }
            wait("the many", || tray.borrow().items().len() == 18).await;
            sleep(1500).await;
            assert_eq!(tray.borrow().items().len(), 18, "16 of one sender");
            drop(many);
            wait("them gone", || tray.borrow().items().len() == 2).await;
        })
        .await;
    });
}

#[test]
fn actions_reach_the_item() {
    let Some(bus) = Bus::new() else { return };
    zruntime::block_on(async {
        let tray = tray(&bus);
        drive(&[&tray], async {
            ready(&tray).await;
            let address = bus.address();
            let app = App::new(&address, item::PATH, spec("a")).await.unwrap();
            app.register(item::PATH).await.unwrap();
            titled(&tray, &["a"]).await;
            let key = tray.borrow().items()[0].key;
            let (x, y) = (21, 300);
            for command in [
                tray::Command::Activate {
                    key,
                    x,
                    y,
                    token: Some("t1".into()),
                },
                tray::Command::Secondary {
                    key,
                    x,
                    y,
                    token: None,
                },
                tray::Command::ContextMenu { key, x, y },
                tray::Command::Scroll { key, delta: -1 },
            ] {
                tray.borrow_mut().send(command);
            }
            wait("the calls", || app.calls().len() == 5).await;
            assert_eq!(
                app.calls(),
                [
                    "Token t1",
                    "Activate 21 300",
                    "SecondaryActivate 21 300",
                    "ContextMenu 21 300",
                    "Scroll -1 vertical"
                ]
            );

            app.change(|s| s.activate = false);
            tray.borrow_mut().send(tray::Command::Activate {
                key,
                x,
                y,
                token: None,
            });
            let mut notices = Vec::new();
            wait("the notice", || {
                notices.extend(tray.borrow_mut().take_notices());
                !notices.is_empty()
            })
            .await;
            assert_eq!(notices, [Notice::WantsMenu { key, x, y }]);

            // an item that does not answer delays no other call
            app.change(|s| s.hang = true);
            app.signal("NewTitle").await.unwrap();
            tray.borrow_mut()
                .send(tray::Command::Scroll { key, delta: 1 });
            wait("the scroll", || {
                app.calls().last().unwrap() == "Scroll 1 vertical"
            })
            .await;
            // nothing for a key that is no item
            tray.borrow_mut()
                .send(tray::Command::ContextMenu { key: key + 9, x, y });
        })
        .await;
    });
}

/// Another program's watcher, as waybar has one.
#[derive(Default)]
struct Foreign {
    items: Vec<String>,
}

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl Foreign {
    async fn register_status_notifier_item(
        &mut self,
        service: &str,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) {
        let sender = header.sender().unwrap().to_string();
        let service = if service.starts_with('/') {
            format!("{sender}{service}")
        } else {
            service.to_owned()
        };
        self.items.push(service.clone());
        Self::status_notifier_item_registered(&emitter, &service)
            .await
            .unwrap();
    }

    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.items.clone()
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;
}

#[test]
fn beside_another_watcher_and_after_it() {
    let Some(bus) = Bus::new() else { return };
    zruntime::block_on(async {
        let address = bus.address();
        let foreign = connection::Builder::address(address.as_str())
            .serve_at(WATCHER_PATH, Foreign::default())
            .name(WATCHER)
            .build()
            .await
            .unwrap();
        let early = App::new(&address, item::PATH, spec("early")).await.unwrap();
        early.register(item::PATH).await.unwrap();

        let tray = tray(&bus);
        drive(&[&tray], async {
            titled(&tray, &["early"]).await;
            let late = App::new(&address, item::PATH, spec("late")).await.unwrap();
            late.register(&late.unique()).await.unwrap();
            titled(&tray, &["early", "late"]).await;
            // the other watcher says that one has gone
            let emitter = SignalEmitter::new(&foreign, WATCHER_PATH).unwrap();
            let service = format!("{}{}", late.unique(), item::PATH);
            // the listed form for a bus name
            Foreign::status_notifier_item_unregistered(&emitter, &service)
                .await
                .unwrap();
            titled(&tray, &["early"]).await;

            // it goes; the tray takes over and keeps what it knows
            let observer = client(&bus).await;
            let theirs = owner(&observer, WATCHER).await.unwrap();
            foreign.close().await.unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let now = owner(&observer, WATCHER).await;
                if now.as_ref().is_some_and(|o| *o != theirs) {
                    break;
                }
                assert!(Instant::now() < deadline, "not taken over");
                sleep(10).await;
            }
            assert_eq!(titles(&tray), ["early"]);
            late.register(item::PATH).await.unwrap();
            titled(&tray, &["early", "late"]).await;
            // registering again with the new watcher changes nothing
            early.register(item::PATH).await.unwrap();
            sleep(100).await;
            assert_eq!(titles(&tray), ["early", "late"]);
        })
        .await;
    });
}

#[test]
fn a_second_tray_shows_the_same_and_survives_the_first() {
    let Some(bus) = Bus::new() else { return };
    zruntime::block_on(async {
        let first = tray(&bus);
        drive(&[&first], ready(&first)).await;
        let second = tray(&bus);
        let address = bus.address();
        let one = drive(&[&first, &second], async {
            ready(&second).await;
            let one = App::new(&address, item::PATH, spec("one")).await.unwrap();
            one.register(item::PATH).await.unwrap();
            titled(&first, &["one"]).await;
            titled(&second, &["one"]).await;
            one
        })
        .await;
        drop(first);
        drive(&[&second], async {
            let two = App::new(&address, item::PATH, spec("two")).await.unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            while two.register(item::PATH).await.is_err() {
                assert!(Instant::now() < deadline, "no watcher");
                sleep(10).await;
            }
            titled(&second, &["one", "two"]).await;
            drop(one);
            titled(&second, &["two"]).await;
        })
        .await;
    });
}

#[test]
fn a_lost_bus_empties_the_tray_until_it_returns() {
    let Some(mut bus) = Bus::new() else { return };
    zruntime::block_on(async {
        let tray = tray(&bus);
        drive(&[&tray], async {
            ready(&tray).await;
            let app = App::new(&bus.address(), item::PATH, spec("a"))
                .await
                .unwrap();
            app.register(item::PATH).await.unwrap();
            titled(&tray, &["a"]).await;
            bus.stop();
            wait("no tray", || !tray.borrow().present()).await;
            assert!(titles(&tray).is_empty());
            sleep(300).await;
            bus.start();
            ready(&tray).await;
            let app = App::new(&bus.address(), item::PATH, spec("b"))
                .await
                .unwrap();
            app.register(item::PATH).await.unwrap();
            titled(&tray, &["b"]).await;
        })
        .await;
    });
}

#[test]
fn without_a_bus_there_is_no_tray() {
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        for address in [None, Some("unix:path=/nonexistent/bus".to_owned())] {
            let tray = RefCell::new(Tray::new(&runtime, address, timing()));
            drive(&[&tray], sleep(200)).await;
            assert!(!tray.borrow().present());
            tray.borrow_mut()
                .send(tray::Command::Scroll { key: 1, delta: 1 });
        }
    });
}

/// The next menu notice, or a failure.
async fn menu_notice(tray: &RefCell<Tray>) -> Notice {
    let mut found = None;
    wait("a menu notice", || {
        found = tray
            .borrow_mut()
            .take_notices()
            .into_iter()
            .find(|n| !matches!(n, Notice::WantsMenu { .. }));
        found.is_some()
    })
    .await;
    found.unwrap()
}

fn open(key: u64, id: i32) -> tray::Command {
    tray::Command::OpenMenu {
        key,
        id,
        changed: false,
    }
}

#[test]
fn menus_are_read_told_and_watched() {
    let Some(bus) = Bus::new() else { return };
    zruntime::block_on(async {
        let tray = tray(&bus);
        drive(&[&tray], async {
            ready(&tray).await;
            let with_menu = |title: &str, kind: &str| Spec {
                menu: MENU_PATH.into(),
                menu_kind: kind.into(),
                ..spec(title)
            };
            let app = App::new(&bus.address(), PATH, with_menu("a", "plain"))
                .await
                .unwrap();
            app.register(&app.unique()).await.unwrap();
            titled(&tray, &["a"]).await;
            let key = tray.borrow().items()[0].key;

            tray.borrow_mut().send(open(key, 0));
            let Notice::Menu {
                entry: Some(root), ..
            } = menu_notice(&tray).await
            else {
                panic!("no menu");
            };
            let labels: Vec<&str> = root.children.iter().map(|e| e.label.as_str()).collect();
            assert_eq!(labels[..2], ["Open", "Changes: 0"]);
            assert!(!labels.contains(&"Hidden"));
            assert_eq!(root.find(13).unwrap().label, "The last");
            // A submenu on its own.
            tray.borrow_mut().send(open(key, 12));
            let Notice::Menu {
                id: 12,
                entry: Some(sub),
                ..
            } = menu_notice(&tray).await
            else {
                panic!("no submenu");
            };
            assert_eq!(sub.children.len(), 1);

            // Changes are told only while the menu is watched.
            app.menu_changed().await.unwrap();
            sleep(100).await;
            assert!(tray.borrow_mut().take_notices().is_empty());
            tray.borrow_mut()
                .send(tray::Command::WatchMenu { key, on: true });
            sleep(100).await;
            app.menu_changed().await.unwrap();
            assert_eq!(menu_notice(&tray).await, Notice::MenuChanged { key });
            tray.borrow_mut()
                .send(tray::Command::WatchMenu { key, on: false });
            sleep(100).await;
            app.menu_changed().await.unwrap();
            sleep(100).await;
            assert!(tray.borrow_mut().take_notices().is_empty());

            for (id, event) in [
                (0, MenuEvent::Opened),
                (1, MenuEvent::Clicked),
                (0, MenuEvent::Closed),
            ] {
                let token = (event == MenuEvent::Clicked).then(|| "t".to_owned());
                tray.borrow_mut().send(tray::Command::MenuEvent {
                    key,
                    id,
                    event,
                    token,
                });
            }
            wait("the events", || {
                app.calls().iter().any(|c| c == "Event 0 closed")
            })
            .await;
            let told: Vec<String> = app
                .calls()
                .into_iter()
                .filter(|c| !c.starts_with("AboutToShow"))
                .collect();
            assert_eq!(
                told,
                [
                    "Event 0 opened",
                    "Token t",
                    "Event 1 clicked",
                    "Event 0 closed"
                ]
            );
            assert!(app.calls().contains(&"AboutToShow 12".to_owned()));

            // A huge menu is cut; a silent one and a vanished one give nothing.
            app.change(|s| s.menu_kind = "huge".into());
            tray.borrow_mut().send(open(key, 0));
            let Notice::Menu {
                entry: Some(root), ..
            } = menu_notice(&tray).await
            else {
                panic!("no huge menu");
            };
            assert_eq!(root.children.len(), 512);
            for kind in ["deep", "cycle"] {
                app.change(|s| s.menu_kind = kind.into());
                tray.borrow_mut().send(open(key, 0));
                let notice = menu_notice(&tray).await;
                assert!(matches!(notice, Notice::Menu { entry: Some(_), .. }));
            }
            app.change(|s| s.menu_kind = "hang".into());
            tray.borrow_mut().send(open(key, 0));
            let notice = menu_notice(&tray).await;
            assert!(matches!(notice, Notice::Menu { entry: None, .. }));
            tray.borrow_mut().send(open(key + 1000, 0));
            let notice = menu_notice(&tray).await;
            assert!(matches!(notice, Notice::Menu { entry: None, .. }));
        })
        .await;
    });
}
