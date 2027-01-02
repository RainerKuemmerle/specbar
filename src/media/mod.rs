//! Media players over MPRIS on the session bus. `bus` is one future that the bar's loop polls and
//! that says which player is shown; the bar reads it and sends what the user asks through
//! [`Media`]. Nothing here knows about Wayland or drawing. See `specs/026-media/`.

mod bus;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use zruntime::{Runtime, Shared};

pub use crate::dbus::Timing;

/// What every player's bus name begins with.
pub const PREFIX: &str = "org.mpris.MediaPlayer2.";
/// Of title, artist and album.
const MAX_TEXT: usize = 256;
const MAX_IDENTITY: usize = 64;
/// Commands beyond this many waiting ones are dropped.
const MAX_COMMANDS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    Playing,
    Paused,
    #[default]
    Stopped,
}

/// What a player says of itself, bounded and cleaned by `bus`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Player {
    /// Never used again for another player.
    pub id: u64,
    /// The name it calls itself; never empty.
    pub identity: String,
    pub status: Status,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub can_control: bool,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_next: bool,
    pub can_previous: bool,
    /// When it last started or stopped playing, by a counter; 0 for never.
    pub used: u64,
}

impl Player {
    /// "Title – Artist", what there is of the two, or else the player's name.
    pub fn line(&self) -> String {
        let both = [&self.title, &self.artist]
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" \u{2013} ");
        if both.is_empty() {
            self.identity.clone()
        } else {
            both
        }
    }

    /// Title, artist, album and the player's name, without what is missing.
    pub fn tooltip(&self) -> String {
        [&self.title, &self.artist, &self.album, &self.identity]
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The method that `action` calls, if the player says it can.
    fn method(&self, action: Action) -> Option<&'static str> {
        let (can, method) = match action {
            Action::PlayPause if self.status == Status::Playing => (self.can_pause, "Pause"),
            Action::PlayPause => (self.can_play, "Play"),
            Action::Next => (self.can_next, "Next"),
            Action::Previous => (self.can_previous, "Previous"),
        };
        (self.can_control && can).then_some(method)
    }
}

/// The one to show: among the playing ones, else among all, the one used last; of those never
/// used, the one that appeared last.
fn choose<'a>(players: impl Iterator<Item = &'a Player>) -> Option<&'a Player> {
    players.max_by_key(|p| (p.status == Status::Playing, p.used, p.id))
}

/// Whether `bus_name` is a player that may be shown. `playerctld` only repeats another, and
/// `exclude` has names without the prefix, each with its instances.
fn wanted(bus_name: &str, exclude: &[String]) -> bool {
    let Some(name) = bus_name.strip_prefix(PREFIX) else {
        return false;
    };
    let covers = |entry: &str| {
        name.strip_prefix(entry)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    !name.is_empty() && !covers("playerctld") && !exclude.iter().any(|e| covers(e))
}

/// What the user asks of the player that is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    PlayPause,
    Next,
    Previous,
}

/// Between the bar and the future that serves the bus.
#[derive(Default)]
struct State {
    shown: Option<Player>,
    changed: bool,
    commands: VecDeque<(u64, Action)>,
    /// Wakes the future for a new command.
    waker: Option<Waker>,
}

pub struct Media {
    task: Option<Pin<Box<dyn Future<Output = ()>>>>,
    state: Rc<RefCell<State>>,
}

impl Media {
    /// The players on the bus at `address`, without those in `exclude`. Without a bus there are
    /// none, which is said once.
    ///
    /// Must be polled inside `zruntime::block_on`.
    pub fn new(
        runtime: &Runtime<Shared>,
        address: Option<String>,
        exclude: Vec<String>,
        timing: Timing,
    ) -> Self {
        let state = Rc::<RefCell<State>>::default();
        let task = match address {
            Some(address) => {
                let shared = Rc::clone(&state);
                let task = bus::run(runtime.clone(), address, exclude, timing, shared);
                Some(Box::pin(task) as Pin<Box<dyn Future<Output = ()>>>)
            }
            None => {
                eprintln!("specbar: no session bus; running without media");
                None
            }
        };
        Self { task, state }
    }

    /// Nothing at all, silently.
    pub fn off() -> Self {
        Self {
            task: None,
            state: Rc::default(),
        }
    }

    /// Ready once the player to show differs.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        if let Some(task) = &mut self.task
            && task.as_mut().poll(cx).is_ready()
        {
            self.task = None;
        }
        if self.state.borrow().changed {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }

    /// Whether the player to show changed since the last call.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.state.borrow_mut().changed)
    }

    pub fn shown(&self) -> Option<Player> {
        self.state.borrow().shown.clone()
    }

    /// Asks `action` of the player `id`, at the next poll.
    pub fn send(&mut self, id: u64, action: Action) {
        let mut state = self.state.borrow_mut();
        if self.task.is_some() && state.commands.len() < MAX_COMMANDS {
            state.commands.push_back((id, action));
            if let Some(waker) = state.waker.take() {
                waker.wake();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(id: u64, status: Status, used: u64) -> Player {
        Player {
            id,
            status,
            used,
            identity: "p".to_owned(),
            ..Player::default()
        }
    }

    #[test]
    fn the_playing_one_wins_else_the_one_used_last() {
        use Status::{Paused, Playing, Stopped};
        let shown = |players: &[Player]| choose(players.iter()).map(|p| p.id);
        assert_eq!(shown(&[]), None);
        assert_eq!(
            shown(&[player(1, Playing, 1), player(2, Paused, 5)]),
            Some(1)
        );
        assert_eq!(
            shown(&[player(1, Playing, 7), player(2, Playing, 5)]),
            Some(1)
        );
        assert_eq!(
            shown(&[player(1, Paused, 7), player(2, Stopped, 5)]),
            Some(1)
        );
        // Never used: the newest.
        assert_eq!(
            shown(&[player(1, Paused, 0), player(2, Stopped, 0)]),
            Some(2)
        );
    }

    #[test]
    fn playerctld_and_excluded_players_are_left_out() {
        let exclude = ["firefox".to_owned(), "a.b".to_owned()];
        let is = |name: &str| wanted(&format!("{PREFIX}{name}"), &exclude);
        assert!(is("vlc"));
        assert!(is("firefoxy"));
        assert!(is("a"));
        for name in ["firefox", "firefox.instance_1_2", "a.b", "playerctld", ""] {
            assert!(!is(name), "{name}");
        }
        assert!(!wanted("org.mpris.MediaPlayer2", &[]));
        assert!(!wanted("org.example", &[]));
    }

    #[test]
    fn texts_show_what_there_is() {
        let mut p = player(1, Status::Playing, 0);
        assert_eq!((p.line(), p.tooltip()), ("p".to_owned(), "p".to_owned()));
        p.artist = "A".to_owned();
        assert_eq!(p.line(), "A");
        p.title = "T".to_owned();
        p.album = "L".to_owned();
        assert_eq!(p.line(), "T \u{2013} A");
        assert_eq!(p.tooltip(), "T\nA\nL\np");
    }

    #[test]
    fn only_what_a_player_can_is_asked() {
        let mut p = player(1, Status::Playing, 0);
        (p.can_control, p.can_play, p.can_next) = (true, true, true);
        assert_eq!(p.method(Action::PlayPause), None, "cannot pause");
        p.can_pause = true;
        assert_eq!(p.method(Action::PlayPause), Some("Pause"));
        p.status = Status::Stopped;
        assert_eq!(p.method(Action::PlayPause), Some("Play"));
        assert_eq!(p.method(Action::Next), Some("Next"));
        assert_eq!(p.method(Action::Previous), None);
        p.can_control = false;
        assert_eq!(p.method(Action::Next), None);
    }
}
