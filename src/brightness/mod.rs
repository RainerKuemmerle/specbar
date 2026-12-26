//! The screen's backlight: read from `/sys/class/backlight`, watched with inotify and set through
//! logind, which lets the user of the session do so without root. No Wayland or drawing.
//!
//! The kernel notifies `actual_brightness` when it is written and when a driver reports a hotkey
//! (`backlight_generate_event`), so nothing is polled.

use std::cell::RefCell;
use std::future::Future;
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::Duration;

use rustix::fs::inotify::{self, CreateFlags, WatchFlags};
use zbus::{Connection, connection};
use zruntime::{AsyncIo, Runtime, Shared};

const LOGIND: &str = "org.freedesktop.login1";
/// The session of whoever calls.
const SESSION: &str = "/org/freedesktop/login1/session/auto";
const INTERFACE: &str = "org.freedesktop.login1.Session";
/// How long logind may take.
const CALL: Duration = Duration::from_secs(5);
/// Devices that are looked at.
const MAX_DEVICES: usize = 16;

/// Where the kernel lists backlights; `SPECBAR_BACKLIGHT_DIR` names another place, for tests.
pub fn directory() -> PathBuf {
    std::env::var_os("SPECBAR_BACKLIGHT_DIR")
        .unwrap_or_else(|| "/sys/class/backlight".into())
        .into()
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Device {
    name: String,
    path: PathBuf,
    max: u32,
}

/// A small number from a file of the kernel's.
fn number(path: &Path) -> Option<u32> {
    let bytes = crate::file::read(path, 64).ok()?;
    std::str::from_utf8(&bytes).ok()?.trim().parse().ok()
}

/// The backlight to use: the one named `wanted`, else the kind that the kernel's documentation
/// prefers, a firmware's before a platform's before the raw registers.
fn find(dir: &Path, wanted: &str) -> Option<Device> {
    let mut devices: Vec<(u8, Device)> = std::fs::read_dir(dir)
        .ok()?
        .take(MAX_DEVICES)
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok()?;
            if !wanted.is_empty() && name != wanted {
                return None;
            }
            let path = entry.path();
            let max = number(&path.join("max_brightness")).filter(|max| *max > 0)?;
            let kind = crate::file::read(&path.join("type"), 64).unwrap_or_default();
            let rank = match kind.trim_ascii() {
                b"firmware" => 0,
                b"platform" => 1,
                _ => 2,
            };
            Some((rank, Device { name, path, max }))
        })
        .collect();
    devices.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
    Some(devices.into_iter().next()?.1)
}

/// `raw` of `max` in percent.
pub fn percent(raw: u32, max: u32) -> u32 {
    let max = u64::from(max.max(1));
    ((u64::from(raw) * 100 + max / 2) / max).min(100) as u32
}

/// The value after `notches` of the wheel, negative for up. Each notch moves at least by one.
/// Down stops at `min` percent, never at nothing, and leaves alone what is below it already.
pub fn stepped(raw: u32, max: u32, notches: i32, step: u32, min: u32) -> u32 {
    let wide = |percent: u32| u64::from(percent) * u64::from(max);
    let by = ((wide(step) + 50) / 100).max(1) * u64::from(notches.unsigned_abs());
    let lowest = wide(min).div_ceil(100).clamp(1, u64::from(max));
    let raw = u64::from(raw);
    let next = match notches {
        0 => raw,
        n if n < 0 => (raw + by).min(u64::from(max)),
        _ => raw.saturating_sub(by).max(lowest.min(raw)),
    };
    u32::try_from(next).unwrap_or(max)
}

type Call = Pin<Box<dyn Future<Output = zbus::Result<()>>>>;

/// One backlight, for all bars.
pub struct Backlight {
    runtime: Runtime<Shared>,
    /// Of the system bus.
    address: String,
    device: Option<Device>,
    watch: Option<AsyncIo<OwnedFd, Shared>>,
    /// As last read.
    raw: Option<u32>,
    /// What has been asked for and not yet read back.
    target: Option<u32>,
    /// What the call in flight asks for.
    sending: u32,
    call: Option<Call>,
    connection: Rc<RefCell<Option<Connection>>>,
    said: bool,
}

async fn set(
    runtime: Runtime<Shared>,
    address: String,
    connection: Rc<RefCell<Option<Connection>>>,
    name: String,
    raw: u32,
) -> zbus::Result<()> {
    let existing = connection.borrow().clone();
    let bus = match existing {
        Some(bus) => bus,
        None => {
            let build = connection::Builder::address(address.as_str())
                .method_timeout(CALL)
                .build();
            let bus = runtime
                .timeout(CALL, build)
                .await
                .map_err(|_| zbus::Error::Failure("no answer".to_owned()))??;
            *connection.borrow_mut() = Some(bus.clone());
            bus
        }
    };
    let body = ("backlight", name.as_str(), raw);
    bus.call_method(
        Some(LOGIND),
        SESSION,
        Some(INTERFACE),
        "SetBrightness",
        &body,
    )
    .await?;
    Ok(())
}

impl Backlight {
    /// Looks for a backlight in `dir` and watches it.
    ///
    /// Must be called and polled inside `zruntime::block_on`.
    pub fn new(runtime: &Runtime<Shared>, dir: &Path, wanted: &str, address: String) -> Self {
        let device = find(dir, wanted);
        let watch = device.as_ref().and_then(|device| {
            let inotify = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC).ok()?;
            let actual = device.path.join("actual_brightness");
            let file = if actual.exists() {
                actual
            } else {
                device.path.join("brightness")
            };
            let flags = WatchFlags::MODIFY | WatchFlags::CLOSE_WRITE;
            if let Err(e) = inotify::add_watch(&inotify, &file, flags) {
                eprintln!("specbar: cannot watch {}: {e}", file.display());
            }
            AsyncIo::new(runtime, inotify).ok()
        });
        let mut backlight = Self {
            runtime: runtime.clone(),
            address,
            device,
            watch,
            raw: None,
            target: None,
            sending: 0,
            call: None,
            connection: Rc::default(),
            said: false,
        };
        backlight.read();
        backlight
    }

    fn read(&mut self) {
        self.raw = self.device.as_ref().and_then(|device| {
            number(&device.path.join("actual_brightness"))
                .or_else(|| number(&device.path.join("brightness")))
        });
    }

    /// The level to show; `None` without a backlight.
    pub fn percent(&self) -> Option<u32> {
        let max = self.device.as_ref()?.max;
        Some(percent(self.target.or(self.raw)?, max))
    }

    /// Whether a level has been asked for and not yet read back.
    pub fn asked(&self) -> bool {
        self.target.is_some()
    }

    /// The device's name, for the tooltip.
    pub fn name(&self) -> Option<&str> {
        Some(&self.device.as_ref()?.name)
    }

    /// Notches of the wheel, negative for up.
    pub fn scroll(&mut self, notches: i32, step: u32, min: u32) {
        let (Some(device), Some(now)) = (&self.device, self.target.or(self.raw)) else {
            return;
        };
        let next = stepped(now, device.max, notches, step, min);
        if next != now {
            self.target = Some(next);
            self.send();
        }
    }

    /// Asks for the target, unless a call is in flight, which is followed by another.
    fn send(&mut self) {
        let (Some(device), Some(raw), None) = (&self.device, self.target, &self.call) else {
            return;
        };
        self.sending = raw;
        self.call = Some(Box::pin(set(
            self.runtime.clone(),
            self.address.clone(),
            Rc::clone(&self.connection),
            device.name.clone(),
            raw,
        )));
    }

    /// Ready when the level to show may be another, or what was asked has been answered.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let before = (self.percent(), self.asked());
        if let Some(watch) = &self.watch {
            let mut changed = false;
            while let Poll::Ready(Ok(())) = watch.poll_read_with(cx, |inotify| {
                let mut buffer = [MaybeUninit::uninit(); 512];
                inotify::Reader::new(inotify, &mut buffer).next()?;
                Ok(())
            }) {
                changed = true;
            }
            if changed {
                self.read();
            }
        }
        // A new call is made when the one before has ended, and polled at once.
        while let Some(call) = &mut self.call {
            let Poll::Ready(result) = call.as_mut().poll(cx) else {
                break;
            };
            self.call = None;
            match result {
                Ok(()) if self.target != Some(self.sending) => self.send(),
                Ok(()) => {
                    self.said = false;
                    self.target = None;
                    self.read();
                }
                Err(e) => {
                    if !self.said {
                        eprintln!("specbar: cannot set the brightness: {e}");
                        self.said = true;
                    }
                    // Connect again next time.
                    *self.connection.borrow_mut() = None;
                    self.target = None;
                    self.read();
                }
            }
        }
        if (self.percent(), self.asked()) == before {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_never_reaches_black_and_always_moves() {
        // Up and down by 5 % of 1000.
        assert_eq!(stepped(500, 1000, -1, 5, 5), 550);
        assert_eq!(stepped(500, 1000, 2, 5, 5), 400);
        assert_eq!(stepped(60, 1000, 3, 5, 5), 50);
        assert_eq!(stepped(980, 1000, -1, 5, 5), 1000);
        // A coarse backlight moves by one, and stops at one.
        assert_eq!(stepped(3, 7, -1, 5, 5), 4);
        assert_eq!(stepped(3, 7, 1, 5, 5), 2);
        assert_eq!(stepped(1, 7, 9, 5, 5), 1);
        assert_eq!(stepped(2, 7, 1, 5, 0), 1);
        // Below the limit, from elsewhere: down does not raise it.
        assert_eq!(stepped(10, 1000, 1, 5, 5), 10);
        assert_eq!(stepped(0, 1000, 1, 5, 5), 0);
        assert_eq!(stepped(0, 1000, -1, 5, 5), 50);
        assert_eq!(stepped(u32::MAX, u32::MAX, -100, 100, 100), u32::MAX);
        assert_eq!(
            (percent(1, 7), percent(7, 7), percent(9, 7)),
            (14, 100, 100)
        );
    }
}
