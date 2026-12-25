//! The media players against a bus of its own with made-up players: which one is shown and what
//! it is asked, and the item of a running bar.

#[path = "common/bus.rs"]
mod bus;
mod common;
#[path = "common/mpris.rs"]
mod mpris;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::os::unix::net::UnixListener;
use std::pin::{Pin, pin};
use std::sync::mpsc;
use std::task::Poll;
use std::time::{Duration, Instant};

use bus::Bus;
use common::Fake;
use common::session::{LEFT, Popups, RIGHT, Session};
use mpris::Player;
use specbar::media::{self, Action, Media, Status, Timing};
use zbus::export::futures_core::Stream;
use zbus::wire::Variant;
use zbus::{Message, MessageStream};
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

fn start(address: String, exclude: &[&str]) -> RefCell<Media> {
    let runtime = SharedRuntime::current().unwrap();
    let exclude = exclude.iter().map(|&e| e.to_owned()).collect();
    RefCell::new(Media::new(&runtime, Some(address), exclude, timing()))
}

async fn players<const N: usize>(bus: &Bus, names: [&str; N]) -> [Player; N] {
    let mut all = Vec::new();
    for name in names {
        all.push(Player::new(&bus.address(), name).await.unwrap());
    }
    all.try_into().ok().unwrap()
}

/// Polls the media and the players while `test` runs.
async fn drive<T>(media: &RefCell<Media>, players: &[Player], test: impl Future<Output = T>) -> T {
    let mut test = pin!(test);
    let mut serving: Vec<Pin<Box<dyn Future<Output = ()> + '_>>> = players
        .iter()
        .map(|p| Box::pin(p.serve()) as Pin<Box<dyn Future<Output = ()>>>)
        .collect();
    poll_fn(|cx| {
        for serve in &mut serving {
            let _ = serve.as_mut().poll(cx);
        }
        let mut media = media.borrow_mut();
        if media.poll(cx).is_ready() {
            media.take_changed();
            // Registers the wake-up again.
            let _ = media.poll(cx);
        }
        drop(media);
        test.as_mut().poll(cx)
    })
    .await
}

async fn until(what: &str, mut done: impl FnMut() -> bool) {
    let runtime = SharedRuntime::current().unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < deadline, "no {what}");
        runtime.sleep(Duration::from_millis(5)).await;
    }
}

async fn wait(what: &str, media: &RefCell<Media>, done: impl Fn(Option<&media::Player>) -> bool) {
    until(what, || done(media.borrow().shown().as_ref())).await;
}

fn named(name: &'static str) -> impl Fn(Option<&media::Player>) -> bool {
    move |p| p.is_some_and(|p| p.identity == name)
}

async fn say(player: &Player, lines: &[&str]) {
    for line in lines {
        player.command(line).await.unwrap();
    }
}

/// Asks `action` of what is shown and returns what `player` hears.
async fn ask(media: &RefCell<Media>, player: &Player, action: Action) -> Vec<String> {
    let id = media.borrow().shown().unwrap().id;
    media.borrow_mut().send(id, action);
    let mut asked = Vec::new();
    until("a call", || {
        asked.extend(player.asked());
        !asked.is_empty()
    })
    .await;
    asked
}

#[test]
fn the_playing_player_wins_else_the_one_used_last() {
    let Some(bus) = Bus::new() else {
        return;
    };
    zruntime::block_on(async {
        let all = players(&bus, ["alpha", "beta"]).await;
        let [alpha, beta] = &all;
        say(
            alpha,
            &[
                "title One",
                "artist Ann, Bo",
                "album First",
                "status Playing",
            ],
        )
        .await;
        // There before the bar.
        alpha.appear().await.unwrap();
        let media = start(bus.address(), &[]);
        drive(&media, &all, async {
            wait("alpha", &media, named("alpha")).await;
            let shown = media.borrow().shown().unwrap();
            assert_eq!(shown.line(), "One \u{2013} Ann, Bo");
            assert_eq!(shown.tooltip(), "One\nAnn, Bo\nFirst\nalpha");
            assert_eq!(shown.status, Status::Playing);

            say(alpha, &["title Two"]).await;
            wait("the next title", &media, |p| {
                p.is_some_and(|p| p.title == "Two")
            })
            .await;

            say(beta, &["status Paused"]).await;
            beta.appear().await.unwrap();
            say(beta, &["status Playing"]).await;
            wait("the one that started last", &media, named("beta")).await;
            say(beta, &["status Paused"]).await;
            wait("the one still playing", &media, named("alpha")).await;
            say(alpha, &["status Paused"]).await;
            wait("the one used last", &media, |p| {
                p.is_some_and(|p| p.identity == "alpha" && p.status == Status::Paused)
            })
            .await;

            // A click plays it, and then pauses it.
            assert_eq!(ask(&media, alpha, Action::PlayPause).await, ["Play"]);
            wait("playing", &media, |p| {
                p.is_some_and(|p| p.status == Status::Playing)
            })
            .await;
            assert_eq!(ask(&media, alpha, Action::PlayPause).await, ["Pause"]);
            assert_eq!(ask(&media, alpha, Action::Next).await, ["Next"]);
            assert_eq!(ask(&media, alpha, Action::Previous).await, ["Previous"]);
            assert!(beta.asked().is_empty());

            // What it cannot do is not asked of it.
            say(alpha, &["can next=0"]).await;
            wait("no next", &media, |p| p.is_some_and(|p| !p.can_next)).await;
            let id = media.borrow().shown().unwrap().id;
            media.borrow_mut().send(id, Action::Next);
            assert_eq!(ask(&media, alpha, Action::Previous).await, ["Previous"]);

            say(alpha, &["identity Alpha Player"]).await;
            wait("its new name", &media, named("Alpha Player")).await;
            // A new name while the player is being read, which began with the old one.
            say(alpha, &["rename-on-read Alpha Again", "title Next"]).await;
            wait("the name told during a read", &media, named("Alpha Again")).await;

            say(alpha, &["vanish"]).await;
            wait("beta", &media, named("beta")).await;
            say(beta, &["vanish"]).await;
            wait("nothing", &media, |p| p.is_none()).await;
            // Back again, as after a restart.
            say(beta, &["appear"]).await;
            wait("beta again", &media, |p| {
                p.is_some_and(|p| p.identity == "beta" && p.id > id + 1)
            })
            .await;
        })
        .await;
    });
}

#[test]
fn repeaters_excluded_players_and_second_names_are_not_shown_twice() {
    let Some(bus) = Bus::new() else {
        return;
    };
    zruntime::block_on(async {
        let all = players(&bus, ["playerctld", "other.instance7", "real"]).await;
        let [mirror, other, real] = &all;
        for player in &all {
            say(player, &["status Playing"]).await;
        }
        mirror.appear().await.unwrap();
        other.appear().await.unwrap();
        let media = start(bus.address(), &["other"]);
        drive(&media, &all, async {
            say(real, &["status Paused"]).await;
            real.appear().await.unwrap();
            say(real, &["also real.again"]).await;
            wait("the real one", &media, named("real")).await;
            let first = media.borrow().shown().unwrap().id;
            // Long enough for a second read, if one were coming.
            let runtime = SharedRuntime::current().unwrap();
            runtime.sleep(Duration::from_millis(300)).await;
            assert_eq!(real.reads(), 1, "one player, read once");
            // Its first name goes: the second stands for it.
            say(real, &["vanish"]).await;
            wait("the second name", &media, |p| {
                p.is_some_and(|p| p.id != first)
            })
            .await;
            assert_eq!(mirror.reads() + other.reads(), 0);
        })
        .await;
    });
}

/// A bus of a single player, `:1.9`, that is there from the start and takes a second name while
/// the owner of its first is still being asked for. A real bus gives no hold of that moment.
/// Counts how often the player is read.
async fn slow_owner_bus(socket: UnixListener, status: &Cell<&str>, reads: &Cell<usize>) {
    let runtime = SharedRuntime::current().unwrap();
    let socket = loop {
        match socket.accept() {
            Ok((socket, _)) => break socket,
            Err(_) => runtime.sleep(Duration::from_millis(5)).await,
        }
    };
    let connection = zbus::connection::Builder::unix_stream(socket)
        .server(zbus::Guid::generate())
        .p2p()
        .build()
        .await
        .unwrap();
    let mut stream = MessageStream::from(&connection);
    let mut told = status.get();
    loop {
        let tick = runtime.sleep(Duration::from_millis(5));
        let mut tick = pin!(tick);
        let call = poll_fn(|cx| match Pin::new(&mut stream).poll_next(cx) {
            Poll::Ready(message) => Poll::Ready(message),
            Poll::Pending => tick.as_mut().poll(cx).map(|()| None),
        })
        .await;
        if told != status.get() {
            told = status.get();
            let changed = HashMap::from([("PlaybackStatus", Variant::from(told))]);
            let body = (
                "org.mpris.MediaPlayer2.Player",
                changed,
                Vec::<String>::new(),
            );
            let signal = Message::signal(
                "/org/mpris/MediaPlayer2",
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
            )
            .sender(":1.9")
            .build(&body);
            connection.send(&signal.unwrap()).await.unwrap();
        }
        let Some(Ok(call)) = call else {
            continue;
        };
        let header = call.header();
        match header.member().unwrap().as_str() {
            "Hello" => connection.reply(&header, &":1.1").await.unwrap(),
            "ListNames" => {
                let names = ["org.mpris.MediaPlayer2.real"];
                connection.reply(&header, &names.as_slice()).await.unwrap();
            }
            "GetNameOwner" => {
                let bus = "org.freedesktop.DBus";
                let signal = Message::signal("/org/freedesktop/DBus", bus, "NameOwnerChanged")
                    .sender(bus)
                    .build(&("org.mpris.MediaPlayer2.real.again", "", ":1.9"));
                connection.send(&signal.unwrap()).await.unwrap();
                runtime.sleep(Duration::from_millis(50)).await;
                connection.reply(&header, &":1.9").await.unwrap();
            }
            "GetAll" => {
                let of: String = call.body().deserialize().unwrap();
                let all = if of.ends_with(".Player") {
                    reads.set(reads.get() + 1);
                    HashMap::from([("PlaybackStatus", Variant::from(status.get()))])
                } else {
                    HashMap::from([("Identity", Variant::from("Real"))])
                };
                connection.reply(&header, &all).await.unwrap();
            }
            _ => connection.reply(&header, &()).await.unwrap(),
        }
    }
}

#[test]
fn a_second_name_taken_during_the_start_leaves_no_stale_copy() {
    let path = std::env::temp_dir().join(format!("specbar-slow-owner-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let socket = UnixListener::bind(&path).unwrap();
    socket.set_nonblocking(true).unwrap();
    zruntime::block_on(async {
        let (status, reads) = (Cell::new("Playing"), Cell::new(0));
        let media = start(format!("unix:path={}", path.display()), &[]);
        let mut bus = pin!(slow_owner_bus(socket, &status, &reads));
        let test = drive(&media, &[], async {
            wait("the player", &media, named("Real")).await;
            let runtime = SharedRuntime::current().unwrap();
            runtime.sleep(Duration::from_millis(200)).await;
            assert_eq!(reads.get(), 1, "one player, read once");
            status.set("Paused");
            wait("its pause", &media, |p| {
                p.is_some_and(|p| p.status == Status::Paused)
            })
            .await;
        });
        let mut test = pin!(test);
        poll_fn(|cx| {
            let _ = bus.as_mut().poll(cx);
            test.as_mut().poll(cx)
        })
        .await;
    });
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn nonsense_is_bounded_and_does_no_harm() {
    let Some(bus) = Bus::new() else {
        return;
    };
    zruntime::block_on(async {
        let all = players(&bus, ["odd", "big"]).await;
        let [odd, big] = &all;
        say(odd, &["odd"]).await;
        odd.appear().await.unwrap();
        // The huge answer takes its time on a busy computer.
        let patient = Timing {
            call: Timing::default().call,
            ..timing()
        };
        let runtime = SharedRuntime::current().unwrap();
        let media = Media::new(&runtime, Some(bus.address()), Vec::new(), patient);
        let media = RefCell::new(media);
        drive(&media, &all, async {
            wait("it, with its name from the bus", &media, named("odd")).await;
            let shown = media.borrow().shown().unwrap();
            assert_eq!(shown.status, Status::Stopped);
            assert_eq!((shown.title.as_str(), shown.album.as_str()), ("", ""));
            assert!(!shown.can_control && !shown.can_play);

            say(odd, &["vanish"]).await;
            say(big, &["huge"]).await;
            big.appear().await.unwrap();
            wait("the big one", &media, named("big")).await;
            let shown = media.borrow().shown().unwrap();
            for text in [&shown.title, &shown.artist, &shown.album] {
                assert!(
                    text.chars().count() <= 256 && text.starts_with('x'),
                    "{text}"
                );
                assert!(!text.chars().any(|c| c.is_control() || c == '\u{202e}'));
            }
            say(big, &["noise", "title calm"]).await;
            wait("calm", &media, |p| p.is_some_and(|p| p.title == "calm")).await;
        })
        .await;
    });
}

#[test]
fn many_players_are_bounded() {
    let Some(bus) = Bus::new() else {
        return;
    };
    zruntime::block_on(async {
        let mut all = Vec::new();
        for i in 0..20 {
            let player = Player::new(&bus.address(), &format!("p{i:02}")).await;
            let player = player.unwrap();
            player.appear().await.unwrap();
            all.push(player);
        }
        let media = start(bus.address(), &[]);
        drive(&media, &all, async {
            let read = || all.iter().filter(|p| p.reads() > 0).count();
            until("sixteen", || read() >= 16).await;
            say(&all[0], &["status Playing"]).await;
            wait("the first", &media, named("p00")).await;
            assert_eq!(read(), 16);
        })
        .await;
    });
}

#[test]
fn a_hung_or_flooding_player_delays_only_itself() {
    let Some(bus) = Bus::new() else {
        return;
    };
    zruntime::block_on(async {
        let all = players(&bus, ["hung", "loud", "good"]).await;
        let [hung, loud, good] = &all;
        say(hung, &["status Playing", "hang on"]).await;
        hung.appear().await.unwrap();
        loud.appear().await.unwrap();
        say(good, &["status Playing"]).await;
        good.appear().await.unwrap();
        let media = start(bus.address(), &[]);
        drive(&media, &all, async {
            wait("the good one", &media, named("good")).await;
            let (before, since) = (loud.reads(), Instant::now());
            say(loud, &["flood 2000"]).await;
            say(good, &["title still here"]).await;
            wait("the good one's title", &media, |p| {
                p.is_some_and(|p| p.title == "still here")
            })
            .await;
            assert_eq!(ask(&media, good, Action::Next).await, ["Next"]);
            // Gathered: at most one read for each pause between two, far fewer than the signals.
            let reads = loud.reads() - before;
            let pauses = since.elapsed().as_millis() / timing().reread.as_millis();
            assert!(
                reads as u128 <= pauses + 2 && reads < 1000,
                "{reads} reads for 2000 signals"
            );
        })
        .await;
    });
}

/// A player that stops answering while it is shown stays as it was, and another takes over once
/// that one starts.
#[test]
fn a_shown_player_that_hangs_holds_nothing_up() {
    let Some(bus) = Bus::new() else {
        return;
    };
    zruntime::block_on(async {
        let all = players(&bus, ["stuck", "other"]).await;
        let [stuck, other] = &all;
        say(stuck, &["title Before", "status Playing"]).await;
        stuck.appear().await.unwrap();
        other.appear().await.unwrap();
        let media = start(bus.address(), &[]);
        drive(&media, &all, async {
            wait("stuck", &media, named("stuck")).await;
            say(stuck, &["hang on", "title After"]).await;
            say(other, &["status Playing"]).await;
            wait("the other", &media, named("other")).await;
            say(other, &["vanish"]).await;
            wait("what it said before", &media, |p| {
                p.is_some_and(|p| p.identity == "stuck" && p.title == "Before")
            })
            .await;
        })
        .await;
    });
}

#[test]
fn a_lost_bus_hides_and_comes_back() {
    let Some(mut bus) = Bus::new() else {
        return;
    };
    zruntime::block_on(async {
        let all = players(&bus, ["alpha"]).await;
        all[0].appear().await.unwrap();
        let media = start(bus.address(), &[]);
        drive(&media, &all, wait("alpha", &media, named("alpha"))).await;
        bus.stop();
        drive(&media, &[], wait("nothing", &media, |p| p.is_none())).await;
        bus.start();
        let all = players(&bus, ["beta"]).await;
        all[0].appear().await.unwrap();
        drive(&media, &all, wait("beta", &media, named("beta"))).await;
    });
}

#[test]
fn without_a_bus_there_are_no_players() {
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        let none = Media::new(&runtime, None, Vec::new(), timing());
        assert_eq!(none.shown(), None);
        let media = start("unix:path=/nonexistent/bus".to_owned(), &[]);
        drive(&media, &[], runtime.sleep(Duration::from_millis(300))).await;
        assert_eq!(media.borrow().shown(), None);
    });
}

/// One player on a thread of its own, for a bar that is another process.
struct Served {
    say: mpsc::Sender<String>,
    heard: mpsc::Receiver<String>,
    thread: std::thread::JoinHandle<()>,
}

impl Served {
    fn new(address: String, name: &'static str) -> Self {
        let (say, commands) = mpsc::channel::<String>();
        let (tell, heard) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            zruntime::block_on(async {
                let player = Player::new(&address, name).await.unwrap();
                let runtime = SharedRuntime::current().unwrap();
                let mut serve = pin!(player.serve());
                let mut told = pin!(async {
                    loop {
                        for method in player.asked() {
                            tell.send(method).unwrap();
                        }
                        match commands.try_recv() {
                            Ok(line) => {
                                player.command(&line).await.unwrap();
                                // Done, so that the test may go on.
                                tell.send(format!("did {line}")).unwrap();
                            }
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
        Self { say, heard, thread }
    }

    fn say(&self, lines: &[&str]) {
        for line in lines {
            self.say.send((*line).to_owned()).unwrap();
            let done = format!("did {line}");
            while self.heard.recv_timeout(Duration::from_secs(10)).unwrap() != done {}
        }
    }

    /// The next method it is asked.
    fn hears(&self) -> String {
        self.heard
            .recv_timeout(Duration::from_secs(10))
            .expect("nothing was asked")
    }

    /// Nothing more is asked of it.
    fn quiet(&self) {
        let more = self.heard.recv_timeout(Duration::from_millis(300));
        assert!(more.is_err(), "{more:?}");
    }

    fn end(self) {
        drop(self.say);
        self.thread.join().unwrap();
    }
}

/// A bar with only the media item, on a bus of its own.
fn bar(bus: &Bus, version: Option<u32>) -> Session {
    let mut fake = Fake::new();
    fake.set_env("DBUS_SESSION_BUS_ADDRESS", &bus.address());
    let popups = Popups {
        config: "[panel]\nitems = [\"media\"]\n",
        version,
    };
    Session::start_all(false, false, None, fake, popups)
}

/// Waits for the bar to draw, and until it has nothing more to say.
fn drawn(s: &mut Session) {
    let surface = s.surface;
    s.until(surface, 6);
    s.drain();
}

fn click(s: &mut Session, button: u32) {
    s.drain();
    s.over_y(8);
    s.button(button, true);
    s.button(button, false);
    s.drain();
}

/// One frame of the wheel at `time`, in notches, down if positive.
fn turn(s: &mut Session, time: u32, notches: i32) {
    s.pointer(9, &[0, (120 * notches) as u32]);
    s.pointer(4, &[time, 0, (15 * notches * 256) as u32]);
    s.frame();
}

#[test]
fn the_item_of_a_bar_is_clicked_and_scrolled() {
    let Some(bus) = Bus::new() else {
        return;
    };
    let player = Served::new(bus.address(), "demo");
    let mut s = bar(&bus, None);
    s.drain();
    // Nothing to click without a player.
    click(&mut s, LEFT);

    player.say(&["status Playing", "title Song", "appear"]);
    drawn(&mut s);
    player.quiet();
    click(&mut s, RIGHT);
    player.quiet();
    click(&mut s, LEFT);
    assert_eq!(player.hears(), "Pause");
    // Until the bar has read that it paused, a click asks for the same again.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        click(&mut s, LEFT);
        match player.hears().as_str() {
            "Play" => break,
            other => assert_eq!(other, "Pause"),
        }
        assert!(Instant::now() < deadline, "it never offered to play");
    }
    s.drain();

    // A swipe: many frames close together make one step.
    s.over_y(8);
    for time in [1000, 1010, 1100, 1300] {
        turn(&mut s, time, 2);
    }
    s.drain();
    assert_eq!(player.hears(), "Next");
    player.quiet();
    // Turned within the gesture: the other direction.
    turn(&mut s, 1310, -1);
    assert_eq!(player.hears(), "Previous");
    // After a rest, the same direction again.
    turn(&mut s, 2000, -1);
    assert_eq!(player.hears(), "Previous");
    turn(&mut s, 2300, 1);
    assert_eq!(player.hears(), "Next");
    player.quiet();

    // Quiet as long as the player is: nothing is drawn.
    s.drain();
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(s.commits(), 0);

    player.say(&["vanish"]);
    drawn(&mut s);
    click(&mut s, LEFT);
    player.quiet();
    player.end();
    s.end();
}

#[test]
fn the_item_has_a_tooltip() {
    let Some(bus) = Bus::new() else {
        return;
    };
    let player = Served::new(bus.address(), "demo");
    let mut s = bar(&bus, Some(3));
    s.drain();
    player.say(&["title Song", "appear"]);
    drawn(&mut s);
    s.over_y(8);
    let wm_base = s.wm_base;
    // `xdg_wm_base.create_positioner`, after the delay.
    s.until(wm_base, 1);
    player.end();
    s.end();
}

#[test]
fn a_reload_that_excludes_the_player_hides_it() {
    let Some(bus) = Bus::new() else {
        return;
    };
    let player = Served::new(bus.address(), "demo");
    let mut s = bar(&bus, None);
    s.drain();
    player.say(&["status Playing", "appear"]);
    drawn(&mut s);
    s.save("[panel]\nitems = [\"media\"]\n[media]\nexclude = [\"demo\"]\n");
    drawn(&mut s);
    click(&mut s, LEFT);
    player.quiet();
    s.save("[panel]\nitems = [\"media\"]\n");
    drawn(&mut s);
    // Read again from the start; until then a click finds nothing.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        click(&mut s, LEFT);
        if player.heard.recv_timeout(Duration::from_millis(100)) == Ok("Pause".to_owned()) {
            break;
        }
        assert!(Instant::now() < deadline, "it never came back");
    }
    player.end();
    s.end();
}
