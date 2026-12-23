//! Event sources for the clock: a timer on the wall clock and a watch on the zone file.

use std::ffi::OsString;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::task::{Context, Poll};

use rustix::fs::inotify;
use rustix::io::Errno;
use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
    timerfd_settime,
};
use zruntime::{AsyncIo, Runtime, Shared};

/// A `CLOCK_REALTIME` timer. It fires at once after a suspend that passed its time, and also when
/// the clock is set.
pub struct Alarm {
    timer: AsyncIo<OwnedFd, Shared>,
}

impl Alarm {
    pub fn new(runtime: &Runtime<Shared>) -> io::Result<Self> {
        let timer = timerfd_create(
            TimerfdClockId::Realtime,
            TimerfdFlags::NONBLOCK | TimerfdFlags::CLOEXEC,
        )?;
        Ok(Self {
            timer: AsyncIo::new(runtime, timer)?,
        })
    }

    /// Fires once at `seconds` since the epoch; `None` disarms.
    pub fn set(&self, seconds: Option<i64>) -> io::Result<()> {
        let time = |tv_sec| Timespec { tv_sec, tv_nsec: 0 };
        let value = Itimerspec {
            it_interval: time(0),
            it_value: time(seconds.unwrap_or(0)),
        };
        timerfd_settime(
            self.timer.get_ref(),
            TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET,
            &value,
        )?;
        Ok(())
    }

    /// Ready when the time has come or the clock was set. Either way the alarm is then spent.
    pub fn poll(&self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.timer.poll_read_with(cx, |timer| {
            let mut expirations = [0; 8];
            match rustix::io::read(timer, &mut expirations) {
                Ok(_) | Err(Errno::CANCELED) => Ok(()),
                Err(e) => Err(e.into()),
            }
        })
    }
}

/// Watches the directory of a file for the file being written or replaced, which also covers a
/// symbolic link such as `/etc/localtime`.
pub struct Watch {
    inotify: AsyncIo<OwnedFd, Shared>,
    name: OsString,
}

impl Watch {
    pub fn new(runtime: &Runtime<Shared>, file: &Path) -> io::Result<Self> {
        let name = file
            .file_name()
            .ok_or_else(|| io::Error::other("not a file name"))?
            .to_owned();
        let dir = match file.parent() {
            Some(dir) if !dir.as_os_str().is_empty() => dir,
            _ => Path::new("."),
        };
        let inotify =
            inotify::init(inotify::CreateFlags::NONBLOCK | inotify::CreateFlags::CLOEXEC)?;
        inotify::add_watch(
            &inotify,
            dir,
            inotify::WatchFlags::CREATE
                | inotify::WatchFlags::MOVED_TO
                | inotify::WatchFlags::CLOSE_WRITE
                | inotify::WatchFlags::DELETE,
        )?;
        Ok(Self {
            inotify: AsyncIo::new(runtime, inotify)?,
            name,
        })
    }

    /// Ready when the file has changed.
    pub fn poll(&self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        use std::os::unix::ffi::OsStrExt;

        loop {
            let changed = self.inotify.poll_read_with(cx, |inotify| {
                let mut buffer = [MaybeUninit::uninit(); 4096];
                let mut reader = inotify::Reader::new(inotify, &mut buffer);
                let mut changed = false;
                // Drain the queue, which ends with `AGAIN`.
                let mut any = false;
                loop {
                    match reader.next() {
                        Ok(event) => {
                            any = true;
                            let lost = event.events().contains(inotify::ReadFlags::QUEUE_OVERFLOW);
                            let named = event
                                .file_name()
                                .is_some_and(|n| n.to_bytes() == self.name.as_bytes());
                            changed |= lost || named;
                        }
                        Err(Errno::AGAIN) if any => return Ok(changed),
                        Err(e) => return Err(e.into()),
                    }
                }
            });
            match changed {
                Poll::Ready(Ok(false)) => {}
                Poll::Ready(Ok(true)) => return Poll::Ready(Ok(())),
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::future::poll_fn;
    use std::os::unix::fs::symlink;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use zruntime::SharedRuntime;

    use super::*;

    fn now() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
    }

    #[test]
    fn a_past_alarm_fires_at_once() {
        zruntime::block_on(async {
            let runtime = SharedRuntime::current().unwrap();
            let alarm = Alarm::new(&runtime).unwrap();
            // As after a suspend: the time has passed.
            alarm.set(Some(now() - 3600)).unwrap();
            poll_fn(|cx| alarm.poll(cx)).await.unwrap();
        });
    }

    #[test]
    fn a_future_alarm_waits_and_can_be_disarmed() {
        zruntime::block_on(async {
            let runtime = SharedRuntime::current().unwrap();
            let alarm = Alarm::new(&runtime).unwrap();
            alarm.set(Some(now() + 3600)).unwrap();
            let early = poll_fn(|cx| Poll::Ready(alarm.poll(cx).is_ready())).await;
            assert!(!early);
            alarm.set(None).unwrap();
            runtime.sleep(Duration::from_millis(20)).await;
            assert!(!poll_fn(|cx| Poll::Ready(alarm.poll(cx).is_ready())).await);
        });
    }

    /// Whether the watch reports a change soon.
    async fn reports(runtime: &Runtime<Shared>, watch: &Watch) -> bool {
        let mut sleep = std::pin::pin!(runtime.sleep(Duration::from_millis(200)));
        poll_fn(|cx| {
            if let Poll::Ready(result) = watch.poll(cx) {
                result.unwrap();
                return Poll::Ready(true);
            }
            sleep.as_mut().poll(cx).map(|()| false)
        })
        .await
    }

    #[test]
    fn a_replaced_link_is_noticed_and_other_files_are_not() {
        let dir = std::env::temp_dir().join(format!("specbar-watch-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let link = dir.join("localtime");
        symlink("/nonexistent/a", &link).unwrap();
        zruntime::block_on(async {
            let runtime = SharedRuntime::current().unwrap();
            let watch = Watch::new(&runtime, &link).unwrap();

            std::fs::write(dir.join("other"), "x").unwrap();
            assert!(!reports(&runtime, &watch).await);

            // as `timedatectl` does it
            symlink("/nonexistent/b", dir.join("new")).unwrap();
            std::fs::rename(dir.join("new"), &link).unwrap();
            assert!(reports(&runtime, &watch).await);

            // as `ln -sf` does it
            std::fs::remove_file(&link).unwrap();
            symlink("/nonexistent/c", &link).unwrap();
            assert!(reports(&runtime, &watch).await);
            assert!(!reports(&runtime, &watch).await);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
