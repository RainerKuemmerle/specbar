//! The system tray: StatusNotifierItem over the session bus. `host` talks to the bus, as one
//! future that the bar's loop polls; the bar reads the items and sends commands through [`Tray`].
//! Nothing here knows about Wayland or drawing. See `specs/008-tray-icons/`.

mod host;
pub mod menu;
mod props;
pub mod themed;
mod watcher;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use zruntime::{Runtime, Shared};

pub use self::host::Timing;

/// Commands beyond this many waiting ones are dropped.
const MAX_COMMANDS: usize = 32;
const MAX_TITLE: usize = 256;
const MAX_DESCRIPTION: usize = 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    Passive,
    #[default]
    Active,
    NeedsAttention,
}

/// An image from the bus: straight RGBA, `4 * width * height` bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// One of the three icons of an item: by name, as images, or both.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Icon {
    pub name: String,
    /// In several sizes.
    pub images: Vec<Rc<Image>>,
}

impl Icon {
    pub fn is_empty(&self) -> bool {
        self.name.is_empty() && self.images.is_empty()
    }

    /// The image to scale to `px`: the smallest that is at least as large, else the largest.
    pub fn image(&self, px: u32) -> Option<Rc<Image>> {
        let size = |i: &&Rc<Image>| i.width.max(i.height);
        self.images
            .iter()
            .filter(|i| size(i) >= px)
            .min_by_key(size)
            .or_else(|| self.images.iter().max_by_key(size))
            .cloned()
    }
}

/// What an item says about itself, bounded and cleaned by `props`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Props {
    pub id: String,
    pub title: String,
    pub tooltip_title: String,
    pub tooltip_description: String,
    pub status: Status,
    pub icon: Icon,
    pub attention: Icon,
    pub overlay: Icon,
    /// A directory of the item with its own icons.
    pub theme_path: String,
    /// The object path of its dbusmenu, empty without one.
    pub menu: String,
    pub item_is_menu: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Never used again for another item.
    pub key: u64,
    pub props: Props,
}

impl Item {
    /// The icon to show now.
    pub fn icon(&self) -> &Icon {
        let props = &self.props;
        if props.status == Status::NeedsAttention && !props.attention.is_empty() {
            &props.attention
        } else {
            &props.icon
        }
    }

    fn name(&self) -> &str {
        let props = &self.props;
        [&props.title, &props.tooltip_title, &props.id]
            .into_iter()
            .find(|s| !s.is_empty())
            .map_or("", |s| s)
    }

    /// The text of the tooltip; empty for none. Markup is removed.
    pub fn tooltip(&self) -> String {
        let props = &self.props;
        let title = plain(&props.tooltip_title);
        let title = if title.trim().is_empty() {
            props.title.clone()
        } else {
            title
        };
        let description = plain(&props.tooltip_description);
        let description = description.trim_matches('\n');
        match (title.trim().is_empty(), description.trim().is_empty()) {
            (_, true) => title,
            (true, false) => description.to_owned(),
            (false, false) => format!("{title}\n{description}"),
        }
    }
}

/// Ascending by title, as `systray_sort = ascending`.
fn sort(items: &mut [Item]) {
    items.sort_by_cached_key(|item| (item.name().to_lowercase(), item.key));
}

/// `text` without the markup that tooltips may carry: tags are removed, line breaks kept and the
/// usual character references resolved. A lone `<` or `&` stays.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['<', '&']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(tail) = rest.strip_prefix('<') {
            let is_tag =
                tail.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!');
            match tail.find('>').filter(|_| is_tag) {
                Some(end) => {
                    let tag = tail[..end]
                        .trim_end_matches('/')
                        .trim()
                        .to_ascii_lowercase();
                    let name = tag.split(char::is_whitespace).next().unwrap_or_default();
                    if matches!(name, "br" | "/p" | "/div" | "/tr" | "/li") && !out.ends_with('\n')
                        || name == "br"
                    {
                        out.push('\n');
                    }
                    rest = &tail[end + 1..];
                }
                None => {
                    out.push('<');
                    rest = tail;
                }
            }
        } else {
            let tail = &rest[1..];
            let entity = tail
                .char_indices()
                .take(10)
                .find(|(_, c)| *c == ';')
                .and_then(|(end, _)| Some((entity(&tail[..end])?, end)));
            match entity {
                Some((c, end)) => {
                    out.push(c);
                    rest = &tail[end + 1..];
                }
                None => {
                    out.push('&');
                    rest = tail;
                }
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    })
}

/// At most `max` characters.
fn bounded(mut text: String, max: usize) -> String {
    if let Some((at, _)) = text.char_indices().nth(max) {
        text.truncate(at);
    }
    text
}

/// What the user does to an item. `x` and `y` are where the pointer is on the bar's output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Activate {
        key: u64,
        x: i32,
        y: i32,
        /// From xdg-activation, so that a window of the item may take the focus.
        token: Option<String>,
    },
    Secondary {
        key: u64,
        x: i32,
        y: i32,
        token: Option<String>,
    },
    ContextMenu {
        key: u64,
        x: i32,
        y: i32,
    },
    /// Reads the menu below the entry `id`, 0 for all of it. Answered by [`Notice::Menu`].
    OpenMenu {
        key: u64,
        id: i32,
        /// It said that it changed: read it again, a little later, without preparing it.
        changed: bool,
    },
    /// Tells the application what happened to an entry of its menu.
    MenuEvent {
        key: u64,
        id: i32,
        event: MenuEvent,
        token: Option<String>,
    },
    /// Whether changes of the item's menu are to be told, as [`Notice::MenuChanged`].
    WatchMenu {
        key: u64,
        on: bool,
    },
    /// One notch of the wheel: 1 is down, -1 up.
    Scroll {
        key: u64,
        delta: i32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    Opened,
    Closed,
    Clicked,
}

/// What the tray asks or tells the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The item cannot be activated: show its menu.
    WantsMenu { key: u64, x: i32, y: i32 },
    /// The menu below `id`, or none if the item gave none in time.
    Menu {
        key: u64,
        id: i32,
        entry: Option<Rc<menu::Entry>>,
    },
    /// The watched menu is not what it was.
    MenuChanged { key: u64 },
}

/// Between the bar and the future that serves the bus.
#[derive(Default)]
struct State {
    /// The bus is there, so the tray is shown, even without items.
    present: bool,
    /// Those to show, sorted.
    items: Vec<Item>,
    changed: bool,
    commands: VecDeque<Command>,
    notices: Vec<Notice>,
    /// Wakes the future for a new command.
    waker: Option<Waker>,
}

pub struct Tray {
    task: Option<Pin<Box<dyn Future<Output = ()>>>>,
    state: Rc<RefCell<State>>,
}

/// The address of the session bus. Only what the environment names: not zbus's default, which
/// guesses a path by the user id.
pub fn session_address() -> Option<String> {
    let set = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
    if let Some(address) = set("DBUS_SESSION_BUS_ADDRESS") {
        return Some(address);
    }
    let socket = PathBuf::from(set("XDG_RUNTIME_DIR")?).join("bus");
    let socket = socket.to_str().filter(|_| socket.exists())?;
    let escaped: String = socket
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'/' | b'.' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02x}"),
        })
        .collect();
    Some(format!("unix:path={escaped}"))
}

impl Tray {
    /// A tray on the bus at `address`. Without one there is none, which is said once.
    ///
    /// Must be polled inside `zruntime::block_on`.
    pub fn new(runtime: &Runtime<Shared>, address: Option<String>, timing: Timing) -> Self {
        let state = Rc::<RefCell<State>>::default();
        let task = match address {
            Some(address) => {
                let task = host::run(runtime.clone(), address, timing, Rc::clone(&state));
                Some(Box::pin(task) as Pin<Box<dyn Future<Output = ()>>>)
            }
            None => {
                eprintln!("specbar: no session bus; running without a tray");
                None
            }
        };
        Self { task, state }
    }

    /// No tray at all, silently.
    pub fn off() -> Self {
        Self {
            task: None,
            state: Rc::default(),
        }
    }

    /// Ready once something has changed or a notice waits.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        if let Some(task) = &mut self.task
            && task.as_mut().poll(cx).is_ready()
        {
            self.task = None;
        }
        let state = self.state.borrow();
        if state.changed || !state.notices.is_empty() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }

    /// Whether items, or the tray's presence, changed since the last call.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.state.borrow_mut().changed)
    }

    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.state.borrow_mut().notices)
    }

    pub fn present(&self) -> bool {
        self.state.borrow().present
    }

    pub fn items(&self) -> Vec<Item> {
        self.state.borrow().items.clone()
    }

    pub fn item(&self, key: u64) -> Option<Item> {
        self.state
            .borrow()
            .items
            .iter()
            .find(|i| i.key == key)
            .cloned()
    }

    /// Sent at the next poll.
    pub fn send(&mut self, command: Command) {
        let mut state = self.state.borrow_mut();
        if self.task.is_some() && state.commands.len() < MAX_COMMANDS {
            state.commands.push_back(command);
            if let Some(waker) = state.waker.take() {
                waker.wake();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: u64, title: &str) -> Item {
        Item {
            key,
            props: Props {
                title: title.to_owned(),
                ..Props::default()
            },
        }
    }

    #[test]
    fn sorted_by_title_without_case() {
        let mut items = [item(1, "beta"), item(2, "Alpha"), item(3, "alpha")];
        items[0].props.id = "aaa".into();
        sort(&mut items);
        assert_eq!(items.map(|i| i.key), [2, 3, 1]);
    }

    #[test]
    fn markup_goes_and_text_stays() {
        for (from, to) in [
            ("plain", "plain"),
            ("<b>bold</b> &amp; <i>x</i>", "bold & x"),
            ("a<br/>b<br>c", "a\nb\nc"),
            ("<p>one</p><p>two</p>", "one\ntwo\n"),
            ("1 < 2 > 0 & so on", "1 < 2 > 0 & so on"),
            ("&#x41;&#66;&lt;&unknown;&", "AB<&unknown;&"),
            ("<a href=\"x\">link</a>", "link"),
            ("<open", "<open"),
            ("&éééééééééééé;", "&éééééééééééé;"),
        ] {
            assert_eq!(plain(from), to, "{from}");
        }
    }

    #[test]
    fn a_tooltip_has_title_and_description() {
        let mut item = item(1, "Title");
        assert_eq!(item.tooltip(), "Title");
        item.props.tooltip_description = "<br>more".into();
        assert_eq!(item.tooltip(), "Title\nmore");
        item.props.tooltip_title = "<b>Net</b>".into();
        assert_eq!(item.tooltip(), "Net\nmore");
        item.props = Props::default();
        assert_eq!(item.tooltip(), "");
    }

    #[test]
    fn attention_and_image_sizes() {
        let image = |side| {
            Rc::new(Image {
                width: side,
                height: side,
                rgba: Vec::new(),
            })
        };
        let mut item = item(1, "x");
        item.props.icon.images = vec![image(16), image(48), image(32)];
        let side = |item: &Item, px| item.icon().image(px).unwrap().width;
        assert_eq!(side(&item, 24), 32);
        assert_eq!(side(&item, 33), 48);
        assert_eq!(side(&item, 100), 48);
        item.props.status = Status::NeedsAttention;
        assert_eq!(side(&item, 24), 32, "no attention icon: the icon");
        item.props.attention.name = "alert".into();
        assert_eq!(item.icon().name, "alert");
    }
}
