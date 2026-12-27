//! The configuration file changes: it is read again, and what differs is taken into use while the
//! bar runs. Windows, tray items, what was warned of the battery and started programs stay.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::task::{Context, Poll};

use wayland_client::QueueHandle;
use zruntime::{Runtime, Shared};

use super::{App, battery, ipc_client, ipc_use, marks, power, sections, steps, volume};
use crate::config::{Config, Item, OsdShow, Paint};
use crate::icons::Icons;
use crate::mistakes::List;
use crate::pointer::{Pointer, Scroll};
use crate::watch::Files;
use crate::wayland::{toplevels, workspaces};
use crate::{clock, config};

/// The configuration file and what is watched of it.
pub(super) struct Source {
    /// The file that was named; `None` for the default one.
    explicit: Option<PathBuf>,
    /// `None` without a file to watch.
    files: Option<Files>,
    /// Read, and not yet taken into use.
    read: Option<Config>,
    /// The mistakes that were last reported, not to be reported again, and what the bar says
    /// of them while the file is wrong.
    broken: Option<(String, Trouble)>,
}

/// What the sign on the bar says of a file that was not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Trouble {
    /// The first mistake, in a line.
    pub(super) first: String,
    /// How many more there are.
    pub(super) more: usize,
    /// All of them, for their window.
    pub(super) list: Rc<List>,
}

impl Source {
    pub(super) fn new(runtime: &Runtime<Shared>, explicit: Option<PathBuf>) -> Self {
        let files =
            Config::file(explicit.as_deref()).map(|file| Files::new(runtime, watched(&file)));
        Self {
            explicit,
            files,
            read: None,
            broken: None,
        }
    }

    /// Reads the file as at the start. One with a mistake leaves everything as it is.
    pub(super) fn load(&mut self) {
        // Before the files are read, so that no change falls between. The theme may be another.
        if let (Some(files), Some(file)) = (&mut self.files, Config::file(self.explicit.as_deref()))
        {
            files.set(watched(&file));
        }
        match Config::load(self.explicit.as_deref()) {
            Ok(config) => (self.read, self.broken) = (Some(config), None),
            Err(report) => {
                self.read = None;
                let message = report.render(Paint::for_stderr());
                if self.broken.as_ref().map(|(m, _)| m) != Some(&message) {
                    eprintln!("specbar: {}", message.trim_end());
                }
                // The message has not all of them: the window may differ where it does not.
                let trouble = Trouble {
                    first: report.first().unwrap_or_default(),
                    more: report.mistakes.len().saturating_sub(1),
                    list: Rc::new(List::new(&report)),
                };
                self.broken = Some((message, trouble));
            }
        }
    }

    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let Some(files) = &mut self.files else {
            return Poll::Pending;
        };
        std::task::ready!(files.poll(cx));
        self.load();
        Poll::Ready(())
    }

    /// What is wrong with the file, while it is.
    pub(super) fn trouble(&self) -> Option<&Trouble> {
        self.broken.as_ref().map(|(_, trouble)| trouble)
    }

    /// The command that says all of it.
    pub(super) fn check_command(&self) -> String {
        match &self.explicit {
            Some(path) => format!("specbar --check -c {}", path.display()),
            None => "specbar --check".to_owned(),
        }
    }

    /// Of the configuration file, where relative paths in it start.
    pub(super) fn directory(&self) -> PathBuf {
        let file = Config::file(self.explicit.as_deref());
        let file = file.map(|file| std::path::absolute(&file).unwrap_or(file));
        file.as_deref()
            .and_then(Path::parent)
            .map(Path::to_owned)
            .unwrap_or_default()
    }

    /// What has been read since the last call.
    pub(super) fn changed(&mut self) -> Option<Config> {
        self.read.take()
    }
}

/// The configuration file, and the theme file that it names.
fn watched(file: &Path) -> Vec<PathBuf> {
    let theme = Config::theme_file(file);
    std::iter::once(file.to_owned()).chain(theme).collect()
}

impl App {
    /// Takes `config` into use. Does nothing if it says what the one in use says.
    pub(super) fn apply(&mut self, config: config::Config, queue: &QueueHandle<Self>) {
        if config == self.config {
            return;
        }
        // Nothing that is open or under the pointer need exist in the new one.
        self.close_menu();
        self.close_calendar();
        self.close_volume_panel();
        self.close_script_panel();
        self.close_mistakes();
        self.close_osd();
        self.osd.drop_news();
        self.forget_tooltip();
        self.pointer = Pointer::default();
        self.scroll = Scroll::default();
        self.asked.forget();

        let old = std::mem::replace(&mut self.config, config);
        self.sections = sections(&self.config);
        if self.config.panel.icon_theme != old.panel.icon_theme {
            self.icons = Icons::new(&self.config.panel.icon_theme);
        }
        self.entries = None;
        if self.config.language != old.language {
            self.words = super::words(&self.config);
            self.script_environment = Rc::new(self.words.script_environment());
            // With the applications' names in it, and the tooltip kept of the battery.
            self.app_menu.forget();
            self.battery.retext(&self.words);
        }
        self.load_script_words();
        // The rules are read again with the next name.
        self.keyboard = Default::default();
        self.steps = steps(&self.config);
        self.tooltip_step = clock::step_of(&self.config.clock.tooltip);
        self.calendar.forget_names();
        self.text.trim();

        // What a module needs is started when it appears and stopped when it goes.
        let toggled = |item| self.config.shows(item) != old.shows(item);
        if toggled(Item::Tray) {
            self.tray = super::TrayState::new(&self.config);
        }
        if volume::wanted(&self.config) != volume::wanted(&old) {
            self.volume = super::VolumeState::new(&self.config);
            self.osd.forget_sound();
        } else {
            // What it asks for may be more or less.
            let want = volume::want(&self.config, false);
            self.volume.client.set_want(want);
        }
        if power::wanted(&self.config) != power::wanted(&old)
            || self.config.brightness.device != old.brightness.device
        {
            self.brightness = super::BrightnessState::new(&self.config);
            self.osd.forget_brightness();
        }
        // Without its button nothing could turn it off.
        if !self.config.shows(Item::KeepAwake) {
            self.keep_awake = Default::default();
        }
        // Over the same connection while either still asks.
        if battery::wanted(&self.config) != battery::wanted(&old) {
            self.battery.renew(&self.config);
            self.osd.forget_power();
        } else if toggled(Item::Battery) {
            self.battery.retell();
        }
        if toggled(Item::Media) || self.config.media.exclude != old.media.exclude {
            self.media = super::MediaState::new(&self.config);
        }
        if ipc_use(&self.config) != ipc_use(&old) {
            self.ipc = ipc_client(&self.runtime, &self.config);
            self.placement.reset(&mut self.windows);
        }
        let report = self.config.osd_shows(OsdShow::KeyboardLayout);
        self.ipc.report_switches(report);
        // Nothing from before is news now.
        self.ipc.take_switched();
        self.layouts_changed();
        self.bind_toplevels(queue);
        self.bind_workspaces(queue);

        if self.config.shows(Item::Taskbar) {
            for id in self.windows.ids() {
                self.find_icon(id);
            }
        }
        self.picture_tray();
        self.show_volume();
        for output in &mut self.outputs {
            output.closes = 0;
            if let Some(bar) = &mut output.bar {
                // The same scene may look different now.
                bar.redraw();
            }
        }
        self.tasks_changed();
        self.dirty = true;
    }

    /// The list of windows is for the taskbar, and for the marks of the indicator.
    pub(super) fn bind_toplevels(&mut self, queue: &QueueHandle<Self>) {
        let wanted = self.config.shows(Item::Taskbar) || marks(&self.config) && self.ipc.windows();
        if !wanted {
            if self.toplevels.manager.is_some() {
                self.toplevels.stop();
                self.windows.clear();
            }
            return;
        }
        if let (None, Some(registry), Some((name, version))) = (
            &self.toplevels.manager,
            &self.globals.registry,
            self.globals.toplevels,
        ) {
            let version = version.min(toplevels::VERSION);
            self.toplevels.manager = Some(registry.bind(name, version, queue, ()));
        }
    }

    /// The workspaces are for the indicator, and for the IPC's boxes.
    pub(super) fn bind_workspaces(&mut self, queue: &QueueHandle<Self>) {
        if !(self.ipc.windows() || self.config.shows(Item::Workspaces)) {
            if self.ext.manager.is_some() {
                self.ext.stop();
                self.workspaces.clear();
            }
            return;
        }
        if let (None, Some(registry), Some((name, version))) = (
            &self.ext.manager,
            &self.globals.registry,
            self.globals.workspaces,
        ) {
            let version = version.min(workspaces::VERSION);
            self.ext.manager = Some(registry.bind(name, version, queue, ()));
        }
    }
}
