//! The panel of the volume: a popup that grabs, as the calendar does, and what the pointer, the
//! wheel and the keys do on it. What it looks like is `volume::view`.

use wayland_client::QueueHandle;
use wayland_client::protocol::wl_surface;

use super::{App, BTN_LEFT, FALLBACK_HEIGHT, output_size};
use crate::config::Item;
use crate::keymap::Key;
use crate::layout::{ItemId, Mark};
use crate::pointer::Scroll;
use crate::symbols::Symbol;
use crate::volume::Kind;
use crate::volume::view::{self, Hit, Looks, Page, Section, View};
use crate::wayland::popup::{self, Kind as PopupKind, Parent, Place, Popup};

/// Popup ids of the panel are apart from those of menus, the calendar and tooltips.
const FIRST_ID: u32 = 1 << 29;

// Linux's codes of the keys, for where there is no keymap.
const KEY_ESC: u32 = 1;
const KEY_ENTER: u32 = 28;
const KEY_SPACE: u32 = 57;
const KEY_HOME: u32 = 102;
const KEY_UP: u32 = 103;
const KEY_LEFT: u32 = 105;
const KEY_RIGHT: u32 = 106;
const KEY_END: u32 = 107;
const KEY_DOWN: u32 = 108;
const KEY_KPENTER: u32 = 96;

struct Open {
    bar: u32,
    popup: Popup,
    scale: u32,
    /// The height the panel may take.
    room: i32,
    /// As last drawn, which is what the pointer is over.
    view: View,
    /// The first device shown of each list.
    first: [usize; 2],
    hover: Option<Hit>,
    /// Where the keyboard is; `None` for the output's slider, not yet marked.
    focus: Option<Hit>,
    /// What the left button went down on.
    pressed: Option<Hit>,
    /// The slider that is held, by the device it was of.
    drag: Option<(Kind, u32)>,
    /// To be laid out again.
    stale: bool,
}

#[derive(Default)]
pub(super) struct PanelState {
    open: Option<Open>,
    /// The pointer is on it, here.
    pub(super) under: bool,
    /// The pointer is on the bar with a slider held.
    on_bar: bool,
    at: (f64, f64),
    pub(super) scroll: Scroll<()>,
    popups: u32,
    /// The sound server has said something new.
    pub(super) changed: bool,
}

impl PanelState {
    pub(super) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Open on the bar `bar`.
    pub(super) fn on(&self, bar: u32) -> bool {
        self.open.as_ref().is_some_and(|o| o.bar == bar)
    }

    /// Whether a held slider follows the pointer over the bar.
    pub(super) fn away(&self) -> bool {
        self.on_bar && self.open.as_ref().is_some_and(|o| o.drag.is_some())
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

impl App {
    /// Opens the panel beside the item of the bar under the pointer, for the click of `serial`
    /// and `seat`.
    pub(super) fn open_volume_panel(
        &mut self,
        item: ItemId,
        (serial, seat): (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        self.close_volume_panel();
        self.close_calendar();
        self.close_menu();
        self.close_script_panel();
        let Some(id) = self.pointer_bar else {
            return;
        };
        if self.volume.client.sink().is_none() {
            return;
        }
        let Some((scale, edge, anchor, room)) = self.outputs.iter().find_map(|o| {
            let bar = o.bar.as_ref().filter(|b| b.id == id)?;
            let target = bar.targets.iter().find(|t| t.id == item)?;
            let size = bar.size?;
            let anchor = popup::beside(bar.edge, size, target.rect)?;
            // Beside a horizontal bar, what it leaves of the output.
            let room = if bar.edge.horizontal() {
                let height = output_size(o).map_or(FALLBACK_HEIGHT, |(_, height)| height);
                (height - size.1).max(1)
            } else {
                size.1
            };
            Some((bar.scale(o.scale), bar.edge, anchor, room))
        }) else {
            return;
        };
        // All devices are wanted from now on.
        self.want_of_sound(true);
        let view = self.volume_panel_view(scale, room, [0; 2], None, None);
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
            size: view.size,
            kind: PopupKind::Menu,
            edge,
        };
        let grab = self
            .seats
            .iter()
            .find(|s| s.name == seat)
            .map(|s| (&s.proxy, serial));
        self.panel.popups = self.panel.popups.wrapping_add(1) % FIRST_ID;
        let popup = Popup::new(
            FIRST_ID | self.panel.popups,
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
        self.panel.open = Some(Open {
            bar: id,
            popup,
            scale,
            room,
            view: View::default(),
            first: [0; 2],
            hover: None,
            focus: None,
            pressed: None,
            drag: None,
            stale: true,
        });
    }

    pub(super) fn close_volume_panel(&mut self) {
        self.panel.under = false;
        self.panel.on_bar = false;
        self.panel.scroll.stop();
        if self.panel.open.take().is_some() {
            self.app_menu.keymap.release();
            self.repeat.stop();
            self.want_of_sound(false);
            self.text.trim();
        }
    }

    /// The panel as what is known says, at this scroll, pointer and keyboard.
    fn volume_panel_view(
        &mut self,
        scale: u32,
        room: i32,
        first: [usize; 2],
        hover: Option<Hit>,
        focus: Option<Hit>,
    ) -> View {
        let state = self.volume.client.state();
        let outputs = state.devices(Kind::Output);
        let inputs = state.devices(Kind::Input);
        let defaults = Kind::ALL.map(|kind| state.default_device(kind));
        let config = &self.config;
        let looks = Looks {
            words: &self.words,
            menu: &config.menu,
            volume: &config.volume,
            microphone: &config.microphone_in_use,
        };
        let text = &mut self.text;
        // The configured glyph, unless no installed font has it.
        let mut mark = |glyph: &str, font, symbol| {
            if text.covers(glyph, font) {
                Mark::Glyph(glyph.to_owned())
            } else {
                Mark::Symbol(symbol)
            }
        };
        let [sink, source] = &defaults;
        let output_mark = sink.as_ref().map(|sink| {
            let glyph = super::volume::face(&config.volume, sink).mark;
            let symbol = super::volume::symbol(&config.volume, sink);
            match glyph {
                Mark::Glyph(glyph) => mark(&glyph, &config.volume.font, symbol),
                symbol => symbol,
            }
        });
        let muted = source.as_ref().is_some_and(|s| s.muted);
        let microphone = &config.microphone_in_use;
        let glyph = if muted {
            &microphone.muted_icon
        } else {
            &microphone.icon
        };
        let input_mark = mark(glyph, &microphone.font, Symbol::Microphone(muted));
        let sections = [
            (!outputs.is_empty()).then(|| Section {
                devices: &outputs,
                default: sink.as_ref(),
                mark: output_mark.unwrap_or(Mark::Symbol(Symbol::Muted)),
            }),
            (!inputs.is_empty()).then(|| Section {
                devices: &inputs,
                default: source.as_ref(),
                mark: input_mark,
            }),
        ];
        let lists = sections.iter().flatten().count();
        let metrics = text.line_metrics(&config.menu.font);
        let page = Page {
            sections,
            mixer: config.volume.mixer_command.is_some(),
            first,
            rows: view::rows_for(looks, metrics, lists, room),
            hover,
            focus,
        };
        view::view(looks, &page, scale, text)
    }

    /// Lays the panel out again if anything may have changed, and draws it.
    pub(super) fn update_volume_panel(&mut self, queue: &QueueHandle<Self>) {
        let changed = std::mem::take(&mut self.panel.changed);
        let Some(open) = &mut self.panel.open else {
            return;
        };
        open.stale |= changed;
        // The icon is gone, and the panel with it.
        let Some(sink) = self.volume.client.sink() else {
            return self.close_volume_panel();
        };
        // A slider that is held is of the default device; once that is another, it lets go.
        if let Some((kind, index)) = open.drag {
            let default = match kind {
                Kind::Output => Some(sink.index),
                Kind::Input => {
                    let state = self.volume.client.state();
                    state.default_device(kind).map(|d| d.index)
                }
            };
            if default != Some(index) {
                open.drag = None;
            }
        }
        // Until it is placed there is nothing to draw on or to move.
        if !open.popup.placed() || !std::mem::take(&mut open.stale) {
            return;
        }
        let (scale, room, first) = (open.scale, open.room, open.first);
        let (hover, focus) = (open.hover, open.focus);
        let view = self.volume_panel_view(scale, room, first, hover, focus);
        let (Some(open), Some(shm), Some(wm_base)) = (
            &mut self.panel.open,
            &self.globals.shm,
            &self.globals.wm_base,
        ) else {
            return;
        };
        if view.size != open.popup.place.size {
            let place = Place {
                size: view.size,
                ..open.popup.place
            };
            if !open.popup.reposition(place, wm_base, queue) {
                // Too old a compositor to resize it.
                return self.close_volume_panel();
            }
        }
        if open.popup.ready() {
            open.first = view.first;
            open.view = view;
            open.popup.draw(
                open.view.scene.clone(),
                open.scale,
                &mut self.text,
                &mut self.icons,
                shm,
                queue,
            );
        } else {
            open.stale = true;
        }
    }

    /// What the panel tells the sound server it wants, besides what the items do.
    pub(super) fn want_of_sound(&mut self, panel: bool) {
        let want = crate::volume::client::Want {
            output: self.config.shows(Item::Volume),
            recording: self.config.shows(Item::MicrophoneInUse),
            panel,
        };
        self.volume.client.set_want(want);
    }

    /// Whether `surface` is the panel's, which then has the pointer.
    pub(super) fn panel_enter(&mut self, surface: &wl_surface::WlSurface, x: f64, y: f64) -> bool {
        let ours = |open: &Open| open.popup.surface() == surface;
        if !self.panel.open.as_ref().is_some_and(ours) {
            return false;
        }
        self.panel.under = true;
        self.panel.on_bar = false;
        self.panel.scroll.stop();
        self.pointer_bar = None;
        self.pointer.left();
        self.panel_motion(x, y);
        true
    }

    /// Whether the pointer, now on the bar `bar`, still has a slider of the panel.
    pub(super) fn panel_enter_bar(&mut self, bar: u32, x: f64, y: f64) -> bool {
        let ours = self
            .panel
            .open
            .as_ref()
            .is_some_and(|o| o.bar == bar && o.drag.is_some());
        if ours {
            self.panel.on_bar = true;
            self.panel_motion_on_bar(x, y);
        }
        ours
    }

    /// The pointer at `x` and `y` of the bar, told to the panel in its own terms.
    pub(super) fn panel_motion_on_bar(&mut self, x: f64, y: f64) {
        if let Some(open) = &self.panel.open {
            let (left, top) = open.popup.at;
            self.panel_motion(x - f64::from(left), y - f64::from(top));
        }
    }

    pub(super) fn panel_motion(&mut self, x: f64, y: f64) {
        self.panel.at = (x, y);
        let Some(open) = &mut self.panel.open else {
            return;
        };
        let hover = open.view.hit(x, y);
        open.stale |= hover != open.hover;
        open.hover = hover;
        if let Some((kind, _)) = open.drag {
            self.panel_drag(kind);
        }
    }

    /// Sets the held slider to where the pointer is.
    fn panel_drag(&mut self, kind: Kind) {
        let Some(open) = &self.panel.open else {
            return;
        };
        let max = self.config.volume.max;
        let held = open.drag.map(|d| d.1);
        if let Some((index, percent)) = open.view.value(kind, self.panel.at.0, max)
            && held == Some(index)
        {
            self.volume
                .client
                .change(|state| state.set_percent(kind, index, percent));
        }
    }

    /// The pointer left a surface. A held slider stays held until the button is let go.
    pub(super) fn panel_leave(&mut self) {
        self.panel.on_bar = false;
        if std::mem::take(&mut self.panel.under)
            && let Some(open) = &mut self.panel.open
        {
            open.stale |= open.hover.take().is_some();
            if open.drag.is_none() {
                open.pressed = None;
            }
        }
    }

    /// A button went down or up on the panel.
    pub(super) fn panel_button(
        &mut self,
        button: u32,
        pressed: bool,
        input: (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        if button != BTN_LEFT {
            return;
        }
        let (x, y) = self.panel.at;
        let Some(open) = &mut self.panel.open else {
            return;
        };
        let hit = open.view.hit(x, y);
        if pressed {
            open.pressed = hit;
            if let Some(Hit::Slider(kind, index)) = hit {
                open.drag = Some((kind, index));
                // The keyboard goes on from here, unmarked.
                open.focus = None;
                open.stale = true;
                self.panel_drag(kind);
            }
        } else {
            let was = open.pressed.take();
            if open.drag.take().is_none()
                && was == hit
                && let Some(hit) = hit
            {
                self.panel_activate(hit, input, queue);
            }
        }
    }

    fn panel_activate(&mut self, hit: Hit, input: (u32, u32), queue: &QueueHandle<Self>) {
        match hit {
            Hit::Mute(kind, index) => self.volume.client.change(|state| {
                if let Some(device) = state.device(kind, index) {
                    state.set_mute(kind, index, !device.muted);
                }
            }),
            Hit::Device(kind, index) => self.volume.client.change(|state| {
                state.choose(kind, index);
            }),
            Hit::More(kind, down) => self.panel_list(kind, if down { 1 } else { -1 }),
            Hit::Mixer => {
                if let Some(command) = self.config.volume.mixer_command.clone() {
                    // For the token, the click is on the panel, whose surface has the pointer.
                    self.launch_from_panel(&command, input, queue);
                }
                self.close_volume_panel();
            }
            Hit::Slider(..) => {}
        }
    }

    /// Scrolls a list by `by` devices.
    fn panel_list(&mut self, kind: Kind, by: i32) {
        if let Some(open) = &mut self.panel.open {
            let first = &mut open.first[kind as usize];
            *first = first.saturating_add_signed(by as isize);
            open.stale = true;
        }
    }

    /// Changes a slider by `notches` of the wheel, negative for up.
    fn panel_step(&mut self, kind: Kind, notches: i32) {
        let config = &self.config.volume;
        let (step, max) = (config.step, config.max);
        self.volume.client.change(|state| {
            if let Some(device) = state.default_device(kind) {
                state.scroll(kind, device.index, notches, step, max);
            }
        });
    }

    /// The end of a pointer frame: the wheel changes a volume, or scrolls a list.
    pub(super) fn panel_scrolled(&mut self) {
        let notches = self.panel.scroll.frame(self.panel.under.then_some(()));
        if !self.panel.under || notches == 0 {
            return;
        }
        let Some(open) = &self.panel.open else {
            return;
        };
        let (x, y) = self.panel.at;
        // The whole row of a slider, mute button and number included.
        let row = Kind::ALL.into_iter().find(|kind| {
            let slider = open.view.sliders[*kind as usize];
            slider.is_some_and(|(_, r)| y >= f64::from(r.y) && y < f64::from(r.y + r.height))
        });
        if let Some(kind) = row {
            self.panel_step(kind, notches);
        } else if let Some(Hit::Device(kind, _) | Hit::More(kind, _)) = open.view.hit(x, y) {
            self.panel_list(kind, notches);
        }
    }

    /// A key went down while the panel is open; whether it is one to be repeated.
    pub(super) fn panel_key(
        &mut self,
        code: u32,
        input: (u32, u32),
        queue: &QueueHandle<Self>,
    ) -> bool {
        let key = self.app_menu.keymap.press(code).or_else(|| {
            Some(match code {
                KEY_ESC => Key::Escape,
                KEY_ENTER | KEY_KPENTER => Key::Enter,
                KEY_SPACE => Key::Text(" ".to_owned()),
                KEY_UP => Key::Up,
                KEY_DOWN => Key::Down,
                KEY_LEFT => Key::Left,
                KEY_RIGHT => Key::Right,
                KEY_HOME => Key::Home,
                KEY_END => Key::End,
                _ => return None,
            })
        });
        let Some(open) = &self.panel.open else {
            return false;
        };
        // What is not there any more leaves the keyboard on the output's slider.
        let focus = open.focus.filter(|f| open.view.order.contains(f));
        let start = open
            .view
            .order
            .iter()
            .find(|h| matches!(h, Hit::Slider(..)))
            .copied();
        let at = focus.or(start);
        let kind = match at {
            Some(Hit::Mute(kind, _) | Hit::Slider(kind, _) | Hit::Device(kind, _)) => kind,
            _ => Kind::Output,
        };
        // The mark is seen once the keyboard is used.
        if key.is_some()
            && let Some(open) = &mut self.panel.open
            && open.focus != at
        {
            open.focus = at;
            open.stale = true;
        }
        match key {
            Some(Key::Escape) => self.close_volume_panel(),
            Some(Key::Left) => self.panel_step(kind, 1),
            Some(Key::Right) => self.panel_step(kind, -1),
            Some(Key::Home | Key::End) => {
                let max = self.config.volume.max;
                let percent = if key == Some(Key::Home) { 0 } else { max };
                self.volume.client.change(|state| {
                    if let Some(device) = state.default_device(kind) {
                        state.set_percent(kind, device.index, percent);
                    }
                });
            }
            Some(Key::Up) => self.panel_focus(at, -1),
            Some(Key::Down) => self.panel_focus(at, 1),
            Some(Key::Enter) => {
                if let Some(hit) = focus {
                    self.panel_activate(hit, input, queue);
                }
            }
            Some(Key::Text(ref text)) if text == " " => {
                if let Some(hit) = focus {
                    self.panel_activate(hit, input, queue);
                }
            }
            Some(Key::Text(ref text)) if text.eq_ignore_ascii_case("m") => {
                self.volume.client.change(|state| {
                    if let Some(device) = state.default_device(kind) {
                        state.set_mute(kind, device.index, !device.muted);
                    }
                });
            }
            _ => {}
        }
        matches!(key, Some(Key::Left | Key::Right | Key::Up | Key::Down))
    }

    /// Moves the keyboard's mark by one control, and a list to where it is.
    fn panel_focus(&mut self, from: Option<Hit>, by: i32) {
        let Some(open) = &mut self.panel.open else {
            return;
        };
        let order = &open.view.order;
        let at = from.and_then(|hit| order.iter().position(|h| *h == hit));
        let next = at.map_or(0, |at| {
            at.saturating_add_signed(by as isize)
                .min(order.len().saturating_sub(1))
        });
        open.focus = order.get(next).copied();
        open.stale = true;
        if let Some(Hit::Device(kind, index)) = open.focus {
            let devices: Vec<u32> = order
                .iter()
                .filter_map(|h| match h {
                    Hit::Device(k, i) if *k == kind => Some(*i),
                    _ => None,
                })
                .collect();
            let shown = open
                .view
                .hits
                .iter()
                .filter(|h| matches!(h.1, Hit::Device(k, _) if k == kind))
                .count();
            if let Some(position) = devices.iter().position(|i| *i == index)
                && shown > 0
            {
                let first = &mut open.first[kind as usize];
                *first = (*first)
                    .min(position)
                    .max((position + 1).saturating_sub(shown));
            }
        }
    }

    /// Runs `command` with an activation token of the click on the panel.
    fn launch_from_panel(
        &mut self,
        command: &str,
        (serial, seat): (u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        let mut shell = std::process::Command::new("sh");
        shell.arg("-c").arg(command);
        crate::launcher::set_token(&mut shell, None);
        let surface = self.panel.open.as_ref().map(|o| o.popup.surface().clone());
        let seat = self.seats.iter().find(|s| s.name == seat);
        let click =
            surface
                .as_ref()
                .zip(seat)
                .map(|(surface, seat)| crate::wayland::activation::Click {
                    serial,
                    seat: &seat.proxy,
                    surface,
                });
        self.activation.launch(shell, click, queue);
    }
}
