//! What `specbar --info` prints: what a report of a problem needs. It runs instead of a bar, so
//! it may wait, but never for long: a compositor or server that hangs is one of its findings.

use std::fmt::Write as _;
use std::io;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType, connect, socket_with};
use wayland_client::protocol::wl_callback::{self, WlCallback};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};

use crate::config::{Checked, Paint};
use crate::i18n::Words;
use crate::script::translations::Folder;
use crate::{battery, volume};

/// For the compositor to tell what it has.
const PATIENCE: Duration = Duration::from_secs(3);

/// The protocols that the bar uses, and what is missing without each.
const PROTOCOLS: [(&str, &str); 12] = [
    ("wl_compositor", "no bar"),
    ("wl_shm", "no bar"),
    ("zwlr_layer_shell_v1", "no bar"),
    ("xdg_wm_base", "no menus, panels or tooltips"),
    ("zwlr_foreign_toplevel_manager_v1", "an empty taskbar"),
    ("ext_workspace_manager_v1", "no workspaces"),
    ("wp_viewporter", "no fractional scales"),
    ("wp_fractional_scale_manager_v1", "no fractional scales"),
    ("wp_cursor_shape_manager_v1", "a plain pointer"),
    (
        "xdg_activation_v1",
        "started programs may not get the focus",
    ),
    ("zwp_idle_inhibit_manager_v1", "no keep-awake"),
    ("wl_data_device_manager", "no copying of a date"),
];

#[derive(Default)]
struct Offered {
    globals: Vec<(String, u32)>,
    done: bool,
}

impl Dispatch<WlRegistry, ()> for Offered {
    fn event(
        found: &mut Self,
        _: &WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            interface, version, ..
        } = event
        {
            found.globals.push((interface, version));
        }
    }
}

impl Dispatch<WlCallback, ()> for Offered {
    fn event(
        found: &mut Self,
        _: &WlCallback,
        _: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        found.done = true;
    }
}

/// What the compositor offers, or what is wrong with it.
fn offered(patience: Duration) -> Result<Vec<(String, u32)>, String> {
    let connection = Connection::connect_to_env().map_err(|e| format!("cannot connect: {e}"))?;
    let lost = |e: &dyn std::fmt::Display| format!("lost the connection: {e}");
    let mut queue: EventQueue<Offered> = connection.new_event_queue();
    let display = connection.display();
    display.get_registry(&queue.handle(), ());
    display.sync(&queue.handle(), ());
    let mut found = Offered::default();
    let until = Instant::now() + patience;
    loop {
        queue.dispatch_pending(&mut found).map_err(|e| lost(&e))?;
        if found.done {
            return Ok(found.globals);
        }
        queue.flush().map_err(|e| lost(&e))?;
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let left = until.saturating_duration_since(Instant::now());
        let left = Timespec::try_from(left).unwrap_or_default();
        let ready = {
            let mut fds = [PollFd::new(&connection, PollFlags::IN)];
            poll(&mut fds, Some(&left))
        };
        match ready {
            Ok(0) => return Err(format!("no answer within {} s", patience.as_secs())),
            Ok(_) => match guard.read() {
                Ok(_) => {}
                Err(wayland_client::backend::WaylandError::Io(e))
                    if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(lost(&e)),
            },
            Err(rustix::io::Errno::INTR) => {}
            Err(e) => return Err(lost(&e)),
        }
    }
}

/// Whether something listens on the socket at `path`. Says nothing to it, and does not wait.
fn listens(path: &Path) -> io::Result<()> {
    let flags = SocketFlags::CLOEXEC | SocketFlags::NONBLOCK;
    let socket = socket_with(AddressFamily::UNIX, SocketType::STREAM, flags, None)?;
    Ok(connect(socket.as_fd(), &SocketAddrUnix::new(path)?)?)
}

/// The path in the first `unix:path=` of a D-Bus address.
fn bus_path(address: &str) -> Option<PathBuf> {
    let (_, rest) = address.split_once("unix:path=")?;
    rest.split([',', ';']).next().map(PathBuf::from)
}

/// One line each, whatever a path or a message has in it.
fn one_line(out: &mut String, name: &str, what: &str) {
    let what: String = what
        .trim_end()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let _ = writeln!(out, "{name}: {what}");
}

/// The report, and whether the configuration is good.
pub fn report(checked: &Checked) -> (String, bool) {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let mut out = format!("specbar {}\n", env!("CARGO_PKG_VERSION"));
    let found = &checked.report;
    let file = checked.file.clone();
    let mut verdict = match &file {
        // The message of a mistake names the file.
        _ if !found.mistakes.is_empty() => format!("bad, {}", found.count()),
        Some(file) if checked.exists => format!("{}, good", file.display()),
        Some(file) => format!("the defaults, no {}", file.display()),
        None => "the defaults".to_owned(),
    };
    if found.mistakes.is_empty() && !found.warnings.is_empty() {
        let _ = write!(verdict, ", {}", found.count());
    }
    one_line(&mut out, "configuration", &verdict);
    for said in found.render(Paint(false)).lines() {
        out.push_str("  ");
        out.push_str(said);
        out.push('\n');
    }
    let mut line = |name: &str, what: &str| one_line(&mut out, name, what);
    if let Some(config) = &checked.config {
        let words = Words::choose(&config.language, var);
        line("language", words.code());
        let home = std::env::var_os("HOME");
        let base = file.map(|file| std::path::absolute(&file).unwrap_or(file));
        let base = base
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(Path::new(""));
        for (name, script) in &config.scripts {
            let folder = Folder::of(
                script.translations.as_deref(),
                &script.spec.exec,
                home.as_deref(),
                base,
            );
            line(&format!("translations of script:{name}"), &folder.told());
        }
    }

    line("desktop", &var("XDG_CURRENT_DESKTOP").unwrap_or_default());
    let display = var("WAYLAND_DISPLAY").unwrap_or_else(|| "WAYLAND_DISPLAY not set".to_owned());
    match offered(PATIENCE) {
        Err(e) => line("compositor", &format!("{display}, {e}")),
        Ok(globals) => {
            let count = |name: &str| globals.iter().filter(|(n, _)| n == name).count();
            line(
                "compositor",
                &format!("{display}, connected, {} outputs", count("wl_output")),
            );
            for (name, without) in PROTOCOLS {
                let version = globals.iter().find(|(n, _)| n == name).map(|(_, v)| v);
                match version {
                    Some(version) => line(&format!("  {name}"), &format!("version {version}")),
                    None => line(&format!("  {name}"), &format!("missing: {without}")),
                }
            }
        }
    }

    let session = var("DBUS_SESSION_BUS_ADDRESS")
        .or_else(|| Some(format!("unix:path={}/bus", var("XDG_RUNTIME_DIR")?)));
    let sockets = [
        (
            "labwc IPC (window list, keyboard layouts)",
            var("LABWC_IPC_SOCK").map(PathBuf::from),
            "LABWC_IPC_SOCK not set",
        ),
        (
            "session bus (tray, media)",
            session.as_deref().and_then(bus_path),
            "no address",
        ),
        (
            "system bus (battery, brightness)",
            bus_path(&battery::system_address()),
            "no socket in its address",
        ),
        (
            "sound server (volume)",
            volume::client::server_address(var),
            "no address of a local one",
        ),
    ];
    for (name, path, none) in sockets {
        match path {
            None => line(name, none),
            Some(path) => match listens(&path) {
                Ok(()) => line(name, &format!("{}, there", path.display())),
                Err(e) => line(name, &format!("{}, {e}", path.display())),
            },
        }
    }
    (
        without_home(&out, var("HOME").as_deref()),
        checked.config.is_some(),
    )
}

/// The report is made to be shown to others: `~` for the home directory, which has a name in it.
fn without_home(text: &str, home: Option<&str>) -> String {
    match home.map(|home| home.trim_end_matches('/')) {
        Some(home) if !home.is_empty() => text.replace(&format!("{home}/"), "~/"),
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_socket_of_a_bus_address() {
        for (address, path) in [
            ("unix:path=/run/user/1/bus", Some("/run/user/1/bus")),
            ("unix:path=/a,guid=12;unix:path=/b", Some("/a")),
            ("tcp:host=x;unix:path=/b", Some("/b")),
            ("unix:abstract=/tmp/x", None),
            ("", None),
        ] {
            assert_eq!(bus_path(address), path.map(PathBuf::from), "{address}");
        }
    }

    #[test]
    fn the_home_directory_is_not_named() {
        let of = |home| without_home("a: /home/u/x and /home/user/y", home);
        assert_eq!(of(Some("/home/u")), "a: ~/x and /home/user/y");
        assert_eq!(of(Some("/home/u/")), "a: ~/x and /home/user/y");
        assert_eq!(of(Some("/")), "a: /home/u/x and /home/user/y");
        assert_eq!(of(None), "a: /home/u/x and /home/user/y");
    }
}
