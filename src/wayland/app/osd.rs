//! The on-screen display: watches what the sound server and the backlight say, and shows a change
//! on a surface of its own, which is there only while it is shown.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use wayland_client::protocol::{wl_output, wl_surface};
use wayland_client::{Proxy, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1;
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::Layer,
    zwlr_layer_surface_v1::{Anchor, ZwlrLayerSurfaceV1},
};
use zruntime::{Shared, Sleep};

use super::{App, MAX_LENGTH, battery, volume};
use crate::battery::Snapshot;
use crate::config::{OsdPosition, OsdShow};
use crate::osd::{self, Asked, Mains, Reading, Settle, Shown, Sound, Watched};
use crate::paint::UNSCALED;
use crate::symbols::Symbol;
use crate::volume::Kind;
use crate::wayland::bar::SCALES;
use crate::wayland::canvas::Canvas;

/// How long the rest of what UPower says about a change of the mains is waited for.
const SETTLE: Duration = Duration::from_millis(250);

#[derive(Default)]
pub(super) struct OsdState {
    volume: Sound,
    microphone: Sound,
    brightness: Watched<()>,
    mains: Mains,
    /// Runs only while a change of the mains is waited out.
    settle: Option<Pin<Box<Sleep<Shared>>>>,
    /// What is to be on the screen.
    shown: Option<Shown>,
    /// That is the power, which follows what UPower says.
    power: bool,
    window: Option<Window>,
    /// Runs only while something is shown.
    timer: Option<Pin<Box<Sleep<Shared>>>>,
}

impl OsdState {
    /// The sound is watched anew: what it says next is only remembered.
    pub(super) fn forget_sound(&mut self) {
        self.volume.forget();
        self.microphone.forget();
    }

    pub(super) fn forget_brightness(&mut self) {
        self.brightness.forget();
    }

    /// UPower is asked anew, or not at all.
    pub(super) fn forget_power(&mut self) {
        self.mains = Mains::default();
        self.settle = None;
    }

    /// What was waited out is as it was to be all along: a file read again shows nothing.
    pub(super) fn drop_news(&mut self) {
        self.mains.settled();
        self.settle = None;
    }
}

/// The surface.
struct Window {
    /// From the same count as the bars' ids, so that events find their surface.
    id: u32,
    canvas: Canvas,
    layer: ZwlrLayerSurfaceV1,
    fractional: Option<WpFractionalScaleV1>,
    /// The global of the output that was asked for.
    output: Option<u32>,
    /// The logical size, once configured.
    size: Option<(i32, i32)>,
    preferred_fraction: Option<u32>,
    preferred_scale: Option<u32>,
    /// Of an output that it is on, for compositors that prefer none.
    output_scale: u32,
}

impl Window {
    /// In 120ths, as a bar's.
    fn scale(&self) -> u32 {
        let whole = self.preferred_scale.unwrap_or(self.output_scale);
        let scale = self
            .preferred_fraction
            .unwrap_or(whole.saturating_mul(UNSCALED));
        scale.clamp(*SCALES.start(), *SCALES.end())
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        if let Some(fractional) = &self.fractional {
            fractional.destroy();
        }
        self.layer.destroy();
        // The canvas then destroys the surface and its buffers.
    }
}

impl App {
    /// Looks at the default output and input, after the sound server has said something.
    pub(super) fn osd_sound(&mut self) {
        let state = self.volume.client.state();
        let at = Instant::now();
        let reading = |percent, muted| Reading { percent, muted };
        let asked = |kind, index| {
            let (level, mute) = state.asked(kind, index);
            Asked { level, mute }
        };
        let sink = state.default_device(Kind::Output);
        let symbol = sink
            .as_ref()
            .map(|sink| volume::symbol(&self.config.volume, sink));
        let now = sink.map(|d| (d.index, reading(d.percent(), d.muted)));
        let ours = now.map_or_else(Asked::default, |(i, _)| asked(Kind::Output, i));
        let output = self.osd.volume.see(now, ours, true, at);
        let now = state
            .default_device(Kind::Input)
            .map(|d| (d.index, reading(d.percent(), d.muted)));
        let ours = now.map_or_else(Asked::default, |(i, _)| asked(Kind::Input, i));
        // Only its mute.
        let input = self.osd.microphone.see(now, ours, false, at);
        if let (Some(reading), Some(symbol)) = (output, symbol) {
            self.show_osd(OsdShow::Volume, level_shown(symbol, reading));
        }
        if let Some(reading) = input {
            let symbol = Symbol::Microphone(reading.muted);
            self.show_osd(OsdShow::Microphone, level_shown(symbol, reading));
        }
    }

    /// The same for the backlight, after every turn of the loop.
    pub(super) fn osd_backlight(&mut self) {
        let Some((percent, level)) = self.brightness.level() else {
            return;
        };
        let reading = Reading {
            percent,
            muted: false,
        };
        let asked = Asked { level, mute: false };
        if let Some(reading) = self.osd.brightness.see(Some(((), reading)), asked, true) {
            let symbol = Symbol::Sun;
            self.show_osd(OsdShow::Brightness, level_shown(symbol, reading));
        }
    }

    /// Takes what UPower says now. A change of the mains is shown once the rest of it has had
    /// time to arrive, and a display that is up follows what comes later still.
    pub(super) fn osd_power(&mut self, snapshot: Option<&Snapshot>) {
        let on_battery = snapshot
            .filter(|s| !s.batteries.is_empty())
            .map(|s| s.on_battery);
        match self.osd.mains.see(on_battery) {
            Settle::Start if self.config.osd_shows(OsdShow::Power) => {
                self.osd.settle = Some(Box::pin(self.runtime.sleep(SETTLE)));
            }
            Settle::Start => {
                self.osd.mains.settled();
            }
            Settle::Stop => self.osd.settle = None,
            Settle::Keep => {}
        }
        // Its time is not started over.
        if self.osd.power
            && !self.osd.mains.settling()
            && let Some(shown) =
                snapshot.and_then(|s| battery::power_shown(&self.config.battery, s))
        {
            self.osd.shown = Some(shown);
        }
    }

    /// Shows the layout that someone else has switched to.
    pub(super) fn osd_layout(&mut self) {
        if !self.ipc.take_switched() || !self.config.osd_shows(OsdShow::KeyboardLayout) {
            return;
        }
        let table = &self.config.keyboard_layout;
        let Some((short, full)) = self.keyboard.names(table) else {
            return;
        };
        let shown = osd::layout(&short, &full);
        self.show_osd(OsdShow::KeyboardLayout, shown);
    }

    fn show_osd(&mut self, what: OsdShow, shown: Shown) {
        if !self.config.osd_shows(what) {
            return;
        }
        let timeout = Duration::from_millis(self.config.osd.timeout.into());
        self.osd.shown = Some(shown);
        self.osd.power = what == OsdShow::Power;
        self.osd.timer = Some(Box::pin(self.runtime.sleep(timeout)));
    }

    /// Ready when the display's time is up and it is gone.
    pub(super) fn poll_osd(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let mut ready = Poll::Pending;
        if let Some(settle) = &mut self.osd.settle
            && settle.as_mut().poll(cx).is_ready()
        {
            self.osd.settle = None;
            let snapshot = self.battery.battery.snapshot();
            if self.osd.mains.settled()
                && let Some(shown) =
                    snapshot.and_then(|s| battery::power_shown(&self.config.battery, &s))
            {
                self.show_osd(OsdShow::Power, shown);
            }
            ready = Poll::Ready(());
        }
        if let Some(timer) = &mut self.osd.timer
            && timer.as_mut().poll(cx).is_ready()
        {
            self.close_osd();
            ready = Poll::Ready(());
        }
        ready
    }

    pub(super) fn close_osd(&mut self) {
        self.osd.timer = None;
        self.osd.shown = None;
        self.osd.power = false;
        if self.osd.window.take().is_some() {
            self.text.trim();
        }
    }

    /// Makes the surface while something is to be shown, and draws it.
    pub(super) fn update_osd(&mut self, queue: &QueueHandle<Self>) {
        let Some(shown) = &self.osd.shown else {
            return;
        };
        let shown = shown.clone();
        if self.osd.window.is_none() {
            self.osd.window = self.osd_window(queue);
            if self.osd.window.is_none() {
                self.close_osd();
            }
        }
        let (Some(window), Some(shm)) = (&mut self.osd.window, &self.globals.shm) else {
            return;
        };
        let Some(size) = window.size else {
            return;
        };
        let scale = window.scale();
        let scene = osd::scene(&self.config.osd, &shown, size, &mut self.text, scale);
        window.canvas.draw(
            scene,
            size,
            scale,
            &mut self.text,
            &mut self.icons,
            shm,
            queue,
        );
    }

    /// A surface above everything, which takes no input and reserves no space.
    fn osd_window(&mut self, queue: &QueueHandle<Self>) -> Option<Window> {
        let (Some(compositor), Some(layer_shell)) =
            (&self.globals.compositor, &self.globals.layer_shell)
        else {
            return None;
        };
        let config = &self.config.osd;
        // One that is not there leaves the choice to the compositor, as none does.
        let output = self
            .outputs
            .iter()
            .find(|o| !config.monitor.is_empty() && o.connector == config.monitor);
        let id = self.next_bar;
        self.next_bar += 1;
        let surface = compositor.create_surface(queue, id);
        let layer = layer_shell.get_layer_surface(
            &surface,
            output.map(|o| &o.proxy),
            Layer::Overlay,
            "specbar-osd".to_owned(),
            queue,
            id,
        );
        let anchor = match config.position {
            OsdPosition::Top => Anchor::Top,
            OsdPosition::Bottom => Anchor::Bottom,
            OsdPosition::Left => Anchor::Left,
            OsdPosition::Right => Anchor::Right,
            OsdPosition::Center => Anchor::empty(),
        };
        layer.set_anchor(anchor);
        let [width, height] = config.size;
        layer.set_size(width, height);
        // Only that of the anchored edge counts.
        let margin = config.margin as i32;
        layer.set_margin(margin, margin, margin, margin);
        // Clicks go through: no part of it takes input.
        let region = compositor.create_region(queue, ());
        surface.set_input_region(Some(&region));
        region.destroy();
        let (fractional, viewport) = self
            .globals
            .viewporter
            .as_ref()
            .zip(self.globals.fractional.as_ref())
            .map(|(viewporter, manager)| {
                (
                    manager.get_fractional_scale(&surface, queue, id),
                    viewporter.get_viewport(&surface, queue, ()),
                )
            })
            .unzip();
        // Without a buffer, to be configured.
        surface.commit();
        Some(Window {
            id,
            canvas: Canvas::new(surface, viewport),
            layer,
            fractional,
            output: output.map(|o| o.name),
            size: None,
            preferred_fraction: None,
            preferred_scale: None,
            output_scale: output.map_or(1, |o| o.scale),
        })
    }

    /// The configure event of a layer surface; `false` if it is not the display's.
    pub(super) fn osd_configure(
        &mut self,
        id: u32,
        serial: u32,
        (width, height): (u32, u32),
    ) -> bool {
        let Some(window) = self.osd.window.as_mut().filter(|w| w.id == id) else {
            return false;
        };
        window.layer.ack_configure(serial);
        let [wanted_width, wanted_height] = self.config.osd.size;
        // Zero leaves the choice to the client.
        let side = |given, wanted| match given {
            0 => wanted,
            given => given,
        };
        window.size = Some((
            side(width, wanted_width).min(MAX_LENGTH) as i32,
            side(height, wanted_height).min(MAX_LENGTH) as i32,
        ));
        window.canvas.invalidate();
        true
    }

    /// The compositor has closed a layer surface; `false` if it is not the display's. The next
    /// change makes another.
    pub(super) fn osd_closed(&mut self, id: u32) -> bool {
        let ours = self.osd.window.as_ref().is_some_and(|w| w.id == id);
        if ours {
            self.close_osd();
        }
        ours
    }

    /// The output of this global has gone.
    pub(super) fn osd_output_gone(&mut self, name: u32) {
        if self
            .osd
            .window
            .as_ref()
            .is_some_and(|w| w.output == Some(name))
        {
            self.close_osd();
        }
    }

    pub(super) fn osd_surface_event(&mut self, id: u32, event: &wl_surface::Event) -> bool {
        let Some(window) = self.osd.window.as_mut().filter(|w| w.id == id) else {
            return false;
        };
        match event {
            wl_surface::Event::PreferredBufferScale { factor } => {
                window.preferred_scale =
                    u32::try_from(*factor).ok().filter(|f| (1..=8).contains(f));
            }
            wl_surface::Event::Enter { output } => {
                let entered = |o: &&super::Output| same(&o.proxy, output);
                if let Some(output) = self.outputs.iter().find(entered) {
                    window.output_scale = output.scale;
                }
            }
            _ => {}
        }
        true
    }

    pub(super) fn osd_fraction(&mut self, id: u32, fraction: u32) -> bool {
        let Some(window) = self.osd.window.as_mut().filter(|w| w.id == id) else {
            return false;
        };
        window.preferred_fraction = Some(fraction).filter(|s| *s > 0);
        true
    }
}

fn level_shown(symbol: Symbol, reading: Reading) -> Shown {
    Shown::Level {
        symbol,
        reading,
        tint: None,
    }
}

fn same(a: &wl_output::WlOutput, b: &wl_output::WlOutput) -> bool {
    a.id() == b.id()
}
