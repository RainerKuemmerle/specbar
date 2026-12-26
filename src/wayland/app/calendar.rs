//! The calendar of the clock: a popup that grabs, as a menu does, and the clipboard that a
//! clicked day goes to.

use std::future::Future;
use std::os::fd::OwnedFd;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager;
use wayland_client::protocol::wl_data_offer::WlDataOffer;
use wayland_client::protocol::wl_data_source::{self, WlDataSource};
use wayland_client::protocol::wl_surface;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child,
};
use zruntime::{Runtime, Shared};

use super::{App, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, output_size};
use crate::calendar::view::{self, Geometry, Hit, Page, View};
use crate::calendar::{self, Month, Months};
use crate::clipboard::Sends;
use crate::clock;
use crate::config::{ClockClick, Item};
use crate::layout::ItemId;
use crate::locale::Names;
use crate::pointer::Scroll;
use crate::wayland::popup::{self, Kind, Parent, Place, Popup};

/// Popup ids of the calendar are apart from those of menus and tooltips.
const FIRST_ID: u32 = 1 << 30;
/// How long the title shows what was copied.
const COPIED: Duration = Duration::from_millis(1500);
/// The size assumed of an output that has said no mode.
const FALLBACK_OUTPUT: (i32, i32) = (1024, 600);
/// Of the text that goes to the clipboard.
const MAX_COPY: usize = 1024;
/// What the copied date is offered as.
const TEXT_TYPES: [&str; 5] = [
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
    "TEXT",
];

// Linux's codes of the keys, which Wayland sends as they are.
const KEY_HOME: u32 = 102;
const KEY_UP: u32 = 103;
const KEY_PAGEUP: u32 = 104;
const KEY_LEFT: u32 = 105;
const KEY_RIGHT: u32 = 106;
const KEY_DOWN: u32 = 108;
const KEY_PAGEDOWN: u32 = 109;

struct Open {
    bar: u32,
    /// What was clicked for; fewer may be shown where there is no room.
    asked: Months,
    popup: Popup,
    geometry: Geometry,
    scale: u32,
    /// The month chosen, the middle one of three or any of a year; `None` for today's, also
    /// after midnight.
    month: Option<Month>,
    /// As last drawn.
    view: View,
    hover: Option<Hit>,
    copied: Option<(Date, String)>,
    /// Until the copied text leaves the title.
    fade: Option<Pin<Box<dyn Future<Output = ()>>>>,
    /// To be laid out again.
    stale: bool,
}

pub(super) struct CalendarState {
    open: Option<Open>,
    /// The calendar's names, read when it is first opened.
    names: Option<Names>,
    /// The pointer is on it, here.
    pub(super) under: bool,
    at: (f64, f64),
    pub(super) scroll: Scroll<()>,
    popups: u32,
    pub(super) manager: Option<WlDataDeviceManager>,
    /// What is on the clipboard while it is ours.
    source: Option<WlDataSource>,
    pub(super) sends: Sends,
}

impl CalendarState {
    pub(super) fn new(runtime: &Runtime<Shared>) -> Self {
        Self {
            open: None,
            names: None,
            under: false,
            at: (0.0, 0.0),
            scroll: Scroll::default(),
            popups: 0,
            manager: None,
            source: None,
            sends: Sends::new(runtime),
        }
    }

    /// The configuration may name others now.
    pub(super) fn forget_names(&mut self) {
        self.names = None;
    }

    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        // What the writes end with changes nothing that is shown.
        while self.sends.poll(cx).is_ready() {}
        let Some(open) = &mut self.open else {
            return Poll::Pending;
        };
        let Some(fade) = &mut open.fade else {
            return Poll::Pending;
        };
        std::task::ready!(fade.as_mut().poll(cx));
        (open.fade, open.copied, open.stale) = (None, None, true);
        Poll::Ready(())
    }

    pub(super) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Open on the bar `bar`.
    pub(super) fn on(&self, bar: u32) -> bool {
        self.open.as_ref().is_some_and(|o| o.bar == bar)
    }

    pub(super) fn has(&self, popup: u32) -> bool {
        self.open.as_ref().is_some_and(|o| o.popup.id == popup)
    }

    pub(super) fn popup(&mut self) -> Option<&mut Popup> {
        self.open.as_mut().map(|o| &mut o.popup)
    }

    pub(super) fn scale(&self) -> u32 {
        self.open
            .as_ref()
            .map_or(crate::paint::UNSCALED, |o| o.scale)
    }
}

/// Texts of a further clock that are about as wide as it gets: the last week of each month, late
/// at night.
fn samples(format: &str, zone: &TimeZone, names: &Names) -> Vec<String> {
    (1..=12)
        .flat_map(|month| (22..=28).map(move |day| (month, day)))
        .filter_map(|(month, day)| {
            let time = jiff::civil::date(2028, month, day).at(23, 58, 58, 0);
            let time = zone.to_zoned_datetime(time).ok()?;
            Some(clock::format(format, time.timestamp(), zone, Some(names)))
        })
        .collect()
}

impl App {
    fn calendar_names(&mut self) -> Names {
        let config = &self.config.calendar;
        let words = &self.words;
        self.calendar
            .names
            .get_or_insert_with(|| {
                config
                    .names
                    .as_deref()
                    .cloned()
                    .unwrap_or_else(|| words.calendar_names().clone())
            })
            .clone()
    }

    fn calendar_zone(&self) -> TimeZone {
        let zone = self.config.calendar.zone.as_ref();
        zone.unwrap_or(&self.time_zone).clone()
    }

    /// How often the further clocks of an open calendar change.
    pub(super) fn calendar_step(&self) -> Option<i64> {
        self.calendar.open.as_ref()?;
        let clocks = self.config.calendar.clocks.iter();
        clocks.map(|c| clock::step_of(&c.format)).min()
    }

    /// What a click with `button` on the clock does.
    pub(super) fn clock_click(&self, button: u32) -> Option<&ClockClick> {
        let clock = &self.config.clock;
        match button {
            BTN_LEFT => Some(&clock.command),
            BTN_MIDDLE => Some(&clock.middle_command),
            BTN_RIGHT => Some(&clock.right_command),
            _ => None,
        }
    }

    /// Whether `button`, down on the bar while the calendar is open, asks for another view of
    /// it: on the clock of its bar, with other months than were asked for.
    pub(super) fn calendar_switches(&self, button: u32) -> bool {
        let (Some(open), Some((bar, item))) = (&self.calendar.open, self.pointer.over()) else {
            return false;
        };
        bar == open.bar
            && self.item_of(bar, item) == Some(Item::Clock)
            && matches!(
                self.clock_click(button),
                Some(&ClockClick::Calendar(months)) if months != open.asked
            )
    }

    /// Opens the calendar of `months` beside the item of the bar under the pointer, for the
    /// click of `serial` and `seat`.
    pub(super) fn open_calendar(
        &mut self,
        item: ItemId,
        months: Months,
        (serial, seat): (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        self.close_calendar();
        self.close_menu();
        self.close_volume_panel();
        self.close_script_panel();
        let Some(id) = self.pointer_bar else {
            return;
        };
        let Some((scale, edge, anchor, room)) = self.outputs.iter().find_map(|o| {
            let bar = o.bar.as_ref().filter(|b| b.id == id)?;
            let target = bar.targets.iter().find(|t| t.id == item)?;
            let size = bar.size?;
            let anchor = popup::beside(bar.edge, size, target.rect)?;
            // What the bar leaves of the output; along the bar, as much as it has itself.
            let output = output_size(o).unwrap_or(FALLBACK_OUTPUT);
            let room = if bar.edge.horizontal() {
                (size.0, output.1 - size.1)
            } else {
                (output.0 - size.0, size.1)
            };
            Some((bar.scale(o.scale), bar.edge, anchor, room))
        }) else {
            return;
        };
        let names = self.calendar_names();
        let system = self.time_zone.clone();
        let clocks: Vec<_> = self
            .config
            .calendar
            .clocks
            .iter()
            .map(|c| {
                let zone = c.zone.as_ref().unwrap_or(&system);
                (c.label.as_str(), samples(&c.format, zone, &names))
            })
            .collect();
        let geometry = view::fit(
            &self.config.calendar,
            &names,
            &clocks,
            scale,
            &mut self.text,
            months,
            room,
        );
        let globals = &self.globals;
        let (Some(compositor), Some(wm_base)) = (&globals.compositor, &globals.wm_base) else {
            return;
        };
        let globals = popup::Globals {
            compositor,
            wm_base,
            viewporter: globals.viewporter.as_ref(),
        };
        let Some(bar) = self
            .outputs
            .iter()
            .filter_map(|o| o.bar.as_ref())
            .find(|b| b.id == id)
        else {
            return;
        };
        let place = Place {
            anchor,
            size: geometry.size,
            kind: Kind::Menu,
            edge,
        };
        let grab = self
            .seats
            .iter()
            .find(|s| s.name == seat)
            .map(|s| (&s.proxy, serial));
        self.calendar.popups = self.calendar.popups.wrapping_add(1) % FIRST_ID;
        let popup = Popup::new(
            FIRST_ID | self.calendar.popups,
            place,
            &Parent::Bar(bar.layer()),
            grab,
            &globals,
            queue,
        );
        // No tooltip over or under it.
        self.tooltips.dismissed = true;
        self.close_tooltip();
        for bar in self.outputs.iter_mut().filter_map(|o| o.bar.as_mut()) {
            bar.popup = None;
        }
        self.calendar.open = Some(Open {
            bar: id,
            asked: months,
            popup,
            geometry,
            scale,
            month: None,
            view: View {
                scene: Vec::new(),
                hits: Vec::new(),
            },
            hover: None,
            copied: None,
            fade: None,
            stale: true,
        });
    }

    pub(super) fn close_calendar(&mut self) {
        self.calendar.under = false;
        self.calendar.scroll.stop();
        if self.calendar.open.take().is_some() {
            self.text.trim();
        }
    }

    /// Lays the calendar out again if it or the time may have changed, and draws it.
    pub(super) fn update_calendar(&mut self, changed: bool, queue: &QueueHandle<Self>) {
        if !self.calendar.is_open() {
            return;
        }
        let names = self.calendar_names();
        let zone = self.calendar_zone();
        let now = Timestamp::now();
        let (Some(open), Some(shm)) = (&mut self.calendar.open, &self.globals.shm) else {
            return;
        };
        if std::mem::take(&mut open.stale) || changed {
            let config = &self.config.calendar;
            let today = calendar::today(now, &zone);
            let clocks: Vec<_> = config
                .clocks
                .iter()
                .map(|c| {
                    let zone = c.zone.as_ref().unwrap_or(&self.time_zone);
                    let time = clock::format(&c.format, now, zone, Some(&names));
                    (c.label.as_str(), time)
                })
                .collect();
            let page = Page {
                month: open.month.unwrap_or_else(|| Month::of(today)),
                today,
                hover: open.hover,
                copied: open
                    .copied
                    .as_ref()
                    .map(|(day, text)| (*day, text.as_str())),
                clocks: &clocks,
            };
            open.view = view::view(config, &names, &open.geometry, &page);
        }
        open.popup.draw(
            open.view.scene.clone(),
            open.scale,
            &mut self.text,
            &mut self.icons,
            shm,
            queue,
        );
    }

    /// Shows the months `by` months from the shown ones, or today's for 0.
    fn turn(&mut self, by: i32) {
        let today = calendar::today(Timestamp::now(), &self.calendar_zone());
        let Some(open) = &mut self.calendar.open else {
            return;
        };
        let months = open.geometry.months;
        let current = Month::of(today);
        let shown = months.anchor(open.month.unwrap_or(current));
        let month = if by == 0 { current } else { shown.plus(by) };
        open.month = Some(month).filter(|m| !months.is_current(*m, current));
        open.stale = true;
    }

    /// How many months one step of the open calendar is.
    fn calendar_step_months(&self) -> i32 {
        let open = self.calendar.open.as_ref();
        open.map_or(1, |o| o.geometry.months.step())
    }

    /// Whether `surface` is the calendar's, which then has the pointer.
    pub(super) fn calendar_enter(
        &mut self,
        surface: &wl_surface::WlSurface,
        x: f64,
        y: f64,
    ) -> bool {
        let ours = |open: &Open| open.popup.surface() == surface;
        if !self.calendar.open.as_ref().is_some_and(ours) {
            return false;
        }
        self.calendar.under = true;
        self.calendar.scroll.stop();
        self.pointer_bar = None;
        self.pointer.left();
        self.calendar_motion(x, y);
        true
    }

    pub(super) fn calendar_motion(&mut self, x: f64, y: f64) {
        self.calendar.at = (x, y);
        if let Some(open) = &mut self.calendar.open {
            let hover = open.view.hit(x, y);
            open.stale |= hover != open.hover;
            open.hover = hover;
        }
    }

    pub(super) fn calendar_leave(&mut self) {
        if std::mem::take(&mut self.calendar.under)
            && let Some(open) = &mut self.calendar.open
        {
            open.stale |= open.hover.take().is_some();
        }
    }

    /// A left button went up on the calendar.
    pub(super) fn calendar_click(&mut self, (serial, seat): (u32, u32), queue: &QueueHandle<Self>) {
        let (x, y) = self.calendar.at;
        let Some(hit) = self.calendar.open.as_ref().and_then(|o| o.view.hit(x, y)) else {
            return;
        };
        match hit {
            Hit::Previous => self.turn(-self.calendar_step_months()),
            Hit::Next => self.turn(self.calendar_step_months()),
            Hit::Title => self.turn(0),
            Hit::Day(day) => self.copy(day, (serial, seat), queue),
        }
    }

    /// The end of a pointer frame: the wheel turns the months.
    pub(super) fn calendar_scrolled(&mut self) {
        let notches = self
            .calendar
            .scroll
            .frame(self.calendar.under.then_some(()));
        if self.calendar.under && notches != 0 {
            self.turn(notches.saturating_mul(self.calendar_step_months()));
        }
    }

    /// A key went down while the bar has the keyboard.
    pub(super) fn calendar_key(&mut self, key: u32) {
        let step = self.calendar_step_months();
        let by = match key {
            KEY_LEFT | KEY_PAGEUP => -step,
            KEY_RIGHT | KEY_PAGEDOWN => step,
            KEY_UP => -12,
            KEY_DOWN => 12,
            KEY_HOME => 0,
            _ => return,
        };
        self.turn(by);
    }

    /// Puts `day` on the clipboard, which needs the serial of the click.
    fn copy(&mut self, day: Date, (serial, seat): (u32, u32), queue: &QueueHandle<Self>) {
        let names = self.calendar_names();
        let zone = self.calendar_zone();
        let Some(manager) = &self.calendar.manager else {
            return;
        };
        let Some(seat) = self.seats.iter_mut().find(|s| s.name == seat) else {
            return;
        };
        // Its first moment, so that also a format with a time has something to say.
        let Ok(start) = zone.to_zoned_datetime(day.at(0, 0, 0, 0)) else {
            return;
        };
        let format = &self.config.calendar.date_format;
        let mut text = clock::format(format, start.timestamp(), &zone, Some(&names));
        while text.len() > MAX_COPY {
            text.pop();
        }
        let device = seat
            .data_device
            .get_or_insert_with(|| manager.get_data_device(&seat.proxy, queue, ()));
        let source = manager.create_data_source(queue, Arc::from(text.as_str()));
        for mime in TEXT_TYPES {
            source.offer(mime.to_owned());
        }
        device.set_selection(Some(&source), serial);
        if let Some(old) = self.calendar.source.replace(source) {
            old.destroy();
        }
        if let Some(open) = &mut self.calendar.open {
            open.copied = Some((day, text));
            open.fade = Some(Box::pin(self.runtime.sleep(COPIED)));
            open.stale = true;
        }
    }
}

impl Dispatch<WlDataSource, Arc<str>> for App {
    fn event(
        app: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        text: &Arc<str>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { fd, .. } => {
                let fd: OwnedFd = fd;
                app.calendar.sends.send(fd, text.as_bytes().to_vec());
            }
            // Something else was copied. One replaced by ours is destroyed already.
            wl_data_source::Event::Cancelled if app.calendar.source.as_ref() == Some(source) => {
                app.calendar.source = None;
                source.destroy();
            }
            _ => {}
        }
    }
}

/// What others put on the clipboard is announced to who has the keyboard. None of it is wanted,
/// so each offer is destroyed.
impl Dispatch<WlDataDevice, ()> for App {
    fn event(
        _: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::Selection { id: Some(offer) }
            | wl_data_device::Event::Enter {
                id: Some(offer), ..
            } if offer.is_alive() => offer.destroy(),
            _ => {}
        }
    }

    event_created_child!(App, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
    ]);
}

delegate_noop!(App: WlDataDeviceManager);
delegate_noop!(App: ignore WlDataOffer);
