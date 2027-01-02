//! The tooltips of the bars: the text of each item, and the popup that shows it. A module gets
//! tooltips by giving its items a text in `tip_text`.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use jiff::Timestamp;
use wayland_client::QueueHandle;

use super::{App, Cell};
use crate::clock;
use crate::config::Item;
use crate::i18n::Key as Word;
use crate::layout::{ItemId, Part, SIGN};
use crate::tooltip::{self, Delay, Hover, Tip};
use crate::wayland::popup::{self, Place};
use crate::windows::Task;

/// An item of one bar.
type Key = (u32, ItemId);

/// Of a workspace's name.
const MAX_NAME_CHARS: usize = 256;
/// Of `+N`: more titles than a tooltip has lines, to be marked as cut.
const MAX_TITLES: usize = 17;
/// And of each, about one line.
const MAX_TITLE_CHARS: usize = 60;

#[derive(Default)]
pub(super) struct Tooltips {
    hover: Hover<Key>,
    delay: Option<Pin<Box<dyn Future<Output = ()>>>>,
    /// By a button, the wheel or the compositor, until the pointer moves.
    pub(super) dismissed: bool,
    /// The text last laid out, at which scale, and how it looks.
    laid_out: Option<(String, u32, Tip)>,
    /// The id of the last popup.
    popups: u32,
}

impl Tooltips {
    /// Ready when the delay has passed.
    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let Some(delay) = &mut self.delay else {
            return Poll::Pending;
        };
        std::task::ready!(delay.as_mut().poll(cx));
        self.delay = None;
        self.hover.elapsed();
        Poll::Ready(())
    }

    /// The item whose tooltip is up.
    pub(super) fn shown(&self) -> Option<Key> {
        self.hover.shown()
    }
}

impl App {
    /// What the tooltip of an item of the bar `bar` says, if it has one.
    fn tip_text(&self, bar: u32, item: ItemId) -> Option<String> {
        if item == SIGN {
            return self.trouble_tooltip();
        }
        let text = match (self.item_of(bar, item)?, item.part) {
            (Item::Launcher, Part::Entry(index)) => match self.button_at(bar, item) {
                Some(name) => self.button_tooltip(name)?,
                None => match self.entries.as_ref()?.launcher.get(index)? {
                    Cell::App(entry) => entry.name.clone(),
                    Cell::Button(_) => return None,
                },
            },
            (Item::Buttons(_), _) => self.button_tooltip(self.button_at(bar, item)?)?,
            (Item::Clock, _) => {
                let clock = &self.config.clock;
                let zone = clock.tooltip_zone.as_ref().unwrap_or(&self.time_zone);
                let names = clock.names.as_deref().or(self.words.clock_names());
                clock::format(&clock.tooltip, Timestamp::now(), zone, names)
            }
            (Item::Tray, Part::Tray(key)) => self.tray.tooltip(key)?,
            (Item::Battery, _) if self.config.battery.tooltip => self.battery.tooltip()?,
            (Item::Volume, _) if self.config.volume.tooltip => self.volume.tooltip(&self.words)?,
            (Item::MicrophoneInUse, _) if self.config.microphone_in_use.tooltip => {
                self.volume.microphone_tooltip(&self.words)?
            }
            (Item::Script(_), _) => self.script_tooltip(bar, item)?,
            (Item::Brightness, _) => self.brightness_tooltip()?,
            (Item::KeepAwake, _) => self.keep_awake_tooltip()?,
            (Item::KeyboardLayout, _) => self.keyboard_layout_tooltip()?,
            (Item::Media, _) => self.media_tooltip()?,
            (Item::Workspaces, Part::Box) if self.config.workspaces.tooltip => {
                let list = self.workspaces.list();
                let at = list.iter().position(|w| w.id == item.group)?;
                let name = tooltip::one_line(&list[at].name, MAX_NAME_CHARS);
                match tooltip::prepare(&name) {
                    Some(_) => name,
                    None => {
                        let number = (at + 1).to_string();
                        self.words.fill(Word::Workspace, &[("number", &number)])
                    }
                }
            }
            (Item::Taskbar, Part::Window(window)) => self.windows.get(window)?.title.clone(),
            (Item::Taskbar, Part::More(_)) => self.hidden_titles(bar, item)?,
            _ => return None,
        };
        (!text.is_empty()).then_some(text)
    }

    /// What the sign says of the file: its first mistake, how many more, and where to look.
    fn trouble_tooltip(&self) -> Option<String> {
        let trouble = self.trouble.as_ref()?;
        let mut text = format!("{}\n{}", self.words.text(Word::MistakeKept), trouble.first);
        if trouble.more > 0 {
            let count = trouble.more.to_string();
            text.push('\n');
            text.push_str(&self.words.fill(Word::MistakeMore, &[("count", &count)]));
        }
        let command = self.source.check_command();
        text.push('\n');
        text.push_str(&self.words.fill(Word::MistakeHint, &[("command", &command)]));
        Some(text)
    }

    /// The titles behind `+N`, one per line.
    fn hidden_titles(&self, bar: u32, more: ItemId) -> Option<String> {
        let tasks: &[Task] = match &self.boxes {
            Some(boxes) => &boxes.iter().find(|b| b.workspace == more.group)?.tasks,
            None => &self.tasks,
        };
        let bar = self
            .outputs
            .iter()
            .filter_map(|o| o.bar.as_ref())
            .find(|b| b.id == bar)?;
        let shown = |window| {
            bar.targets.iter().any(|t| {
                (t.id.module, t.id.group, t.id.part)
                    == (more.module, more.group, Part::Window(window))
            })
        };
        let titles: Vec<String> = tasks
            .iter()
            .filter(|task| !shown(task.window))
            .filter_map(|task| self.windows.get(task.window))
            .map(|window| tooltip::one_line(&window.title, MAX_TITLE_CHARS))
            .filter(|title| !title.trim().is_empty())
            .take(MAX_TITLES)
            .collect();
        Some(titles.join("\n"))
    }

    /// Brings the popup in line with the pointer and with what its item says now.
    pub(super) fn update_tooltip(&mut self, queue: &QueueHandle<Self>) {
        if self.globals.wm_base.is_none() {
            return;
        }
        if self.tooltips.dismissed {
            self.tooltips.hover.dismiss();
            self.tooltips.delay = None;
        } else {
            let menu = self.menus.busy()
                || self.calendar.win.is_open()
                || self.panel.win.is_open()
                || self.script_panel.is_open()
                || self.mistakes.is_open();
            let wanted = self.pointer.over().filter(|_| !menu).filter(|(bar, item)| {
                self.tip_text(*bar, *item)
                    .is_some_and(|text| tooltip::prepare(&text).is_some())
            });
            let config = &self.config.tooltip;
            match self
                .tooltips
                .hover
                .update(wanted, config.show_delay, config.hide_delay)
            {
                Delay::Keep => {}
                Delay::Stop => self.tooltips.delay = None,
                Delay::Start(millis) => {
                    let delay = Duration::from_millis(millis.into());
                    self.tooltips.delay = Some(Box::pin(self.runtime.sleep(delay)));
                }
            }
        }
        if let Some(shown) = self.tooltips.shown()
            && self.show_tooltip(shown, queue).is_none()
        {
            // The item, its bar or its text has gone.
            self.tooltips.hover.dismiss();
        }
        if self.tooltips.shown().is_none() {
            self.close_tooltip();
        }
    }

    /// No tooltip and none on its way, as at the start.
    pub(super) fn forget_tooltip(&mut self) {
        self.close_tooltip();
        self.tooltips.hover.dismiss();
        self.tooltips.delay = None;
        self.tooltips.dismissed = false;
    }

    pub(super) fn close_tooltip(&mut self) {
        if self.tooltips.laid_out.take().is_none() {
            return;
        }
        for bar in self.outputs.iter_mut().filter_map(|o| o.bar.as_mut()) {
            bar.popup = None;
        }
        self.text.trim();
    }

    /// `None` if there is nothing to show any more.
    fn show_tooltip(&mut self, (id, item): Key, queue: &QueueHandle<Self>) -> Option<()> {
        let text = self.tip_text(id, item)?;
        let (scale, size) = self.outputs.iter().find_map(|o| {
            let bar = o.bar.as_ref().filter(|b| b.id == id)?;
            Some((bar.scale(o.scale), bar.size?))
        })?;
        let cached = self
            .tooltips
            .laid_out
            .as_ref()
            .filter(|(t, s, _)| *t == text && *s == scale);
        let tip = match cached {
            Some((_, _, tip)) => tip.clone(),
            None => {
                let tip = tooltip::tip(&self.config.tooltip, &text, scale, &mut self.text)?;
                self.tooltips.laid_out = Some((text, scale, tip.clone()));
                tip
            }
        };
        // One at most.
        for bar in self.outputs.iter_mut().filter_map(|o| o.bar.as_mut()) {
            if bar.id != id {
                bar.popup = None;
            }
        }
        let globals = popup::Globals {
            compositor: self.globals.compositor.as_ref()?,
            wm_base: self.globals.wm_base.as_ref()?,
            viewporter: self.globals.viewporter.as_ref(),
        };
        let shm = self.globals.shm.as_ref()?;
        let bar = self
            .outputs
            .iter_mut()
            .filter_map(|o| o.bar.as_mut())
            .find(|b| b.id == id)?;
        let target = bar.targets.iter().find(|t| t.id == item)?;
        let place = Place {
            anchor: popup::beside(bar.edge, size, target.rect)?,
            edge: bar.edge,
            size: tip.size,
            kind: popup::Kind::Tooltip,
        };
        let replace = match &mut bar.popup {
            Some(popup) => popup.place != place && !popup.reposition(place, globals.wm_base, queue),
            None => true,
        };
        if replace {
            self.tooltips.popups += 1;
            bar.open_popup(self.tooltips.popups, place, &globals, queue);
        }
        let popup = bar.popup.as_mut()?;
        popup.draw(
            tip.scene,
            scale,
            &mut self.text,
            &mut self.icons,
            shm,
            queue,
        );
        Some(())
    }
}
