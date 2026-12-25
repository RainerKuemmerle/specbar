//! The commands of `[script.NAME]`: run once however many bars show them, on the loop, and never
//! left behind. See `specs/020-scripts/`.
//!
//! Each command is started under a small shell that is the leader of a process group of its own.
//! The bar holds the write end of that shell's standard input: should the bar go without a word,
//! the shell sees it close and kills its group.

mod output;
pub mod panel;
pub mod translations;
pub mod view;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::Future;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::pin::Pin;
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use rustix::process::{Pid, PidfdFlags, Signal, kill_process_group, pidfd_open};
use zruntime::{AsyncIo, Runtime, Shared};

pub use output::{Output, clean};

use crate::i18n::{Key, Words};
use crate::spawn::Children;

/// `$1` is the command.
const GUARD: &str = r#"exec 3<&0
( read -r _ <&3; kill -KILL 0 ) >/dev/null 2>&1 &
watcher=$!
sh -c "$1" 3<&- </dev/null
status=$?
kill "$watcher" 2>/dev/null
exit "$status""#;

/// Of the output of one run, and of one line of a script that keeps running.
const MAX_OUTPUT: usize = 16 << 10;
/// Read at once, so that a flood cannot keep the loop.
const MAX_READ: usize = 64 << 10;
/// Between two reads: a script that floods is held up by its full pipe, and the bar redraws at
/// most this often for it.
const PACE: Duration = Duration::from_millis(100);
/// After a click, when the command may have changed what the script reports.
const AFTER_CLICK: Duration = Duration::from_millis(300);
/// The longest wait before a script that keeps ending is started again.
const MAX_BACKOFF: Duration = Duration::from_secs(60);

/// What to run, and how often.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    /// Run by `sh -c`.
    pub exec: String,
    /// `None` for a command that keeps running and prints a line for each update.
    pub interval: Option<Duration>,
    /// Of one run; only with an interval.
    pub timeout: Duration,
    /// What it is told besides the bar's own environment.
    pub environment: Rc<Vec<(String, String)>>,
}

type Sleep = Pin<Box<dyn Future<Output = ()>>>;

struct Running {
    /// `None` once it is reaped or handed on.
    child: Option<Child>,
    /// Who reaps it if it has not ended when this is dropped.
    children: Rc<RefCell<Children>>,
    /// Readable once the guard has ended.
    exited: AsyncIo<OwnedFd, Shared>,
    /// `None` once it has ended.
    stdout: Option<AsyncIo<ChildStdout, Shared>>,
    /// What has been read and not yet used.
    buffer: Vec<u8>,
    /// A line too long to keep is being passed over.
    skipping: bool,
    /// Nothing is read until then.
    pace: Option<Sleep>,
    deadline: Option<Sleep>,
    since: Instant,
}

impl Running {
    /// Kills all that is left of its group, and returns how the leader ended if it already has.
    /// The leader is reaped only after the kill, so that the number is still its own.
    fn finish(&mut self) -> Option<ExitStatus> {
        let mut child = self.child.take()?;
        if let Some(pid) = Pid::from_raw(child.id().cast_signed()) {
            let _ = kill_process_group(pid, Signal::KILL);
        }
        let status = child.try_wait().ok().flatten();
        // Killed, so this does not take long: SIGCHLD collects it.
        if status.is_none() {
            self.children.borrow_mut().adopt(child);
        }
        status
    }

    /// Reads what there is, at most [`MAX_READ`] bytes. Returns whether anything came, and
    /// closes the pipe at its end.
    fn read(&mut self, cx: &mut Context<'_>, lines: Option<&mut Option<Output>>) -> bool {
        let Some(stdout) = &self.stdout else {
            return false;
        };
        let mut chunk = [MaybeUninit::uninit(); 4096];
        let (buffer, skipping) = (&mut self.buffer, &mut self.skipping);
        let mut lines = lines;
        let mut total = 0;
        let mut end = false;
        let waiting = stdout.poll_read_with(cx, |fd| {
            loop {
                match rustix::io::read(fd, &mut chunk) {
                    Ok(([], _)) => {
                        end = true;
                        return Ok(());
                    }
                    Ok((read, _)) => {
                        total += read.len();
                        match &mut lines {
                            Some(last) => take_lines(buffer, skipping, read, last),
                            None => {
                                let room = MAX_OUTPUT - buffer.len();
                                buffer.extend_from_slice(&read[..read.len().min(room)]);
                            }
                        }
                        if total >= MAX_READ {
                            return Ok(());
                        }
                    }
                    Err(rustix::io::Errno::AGAIN) if total > 0 => return Ok(()),
                    Err(e) => return Err(io::Error::from(e)),
                }
            }
        });
        if matches!(waiting, Poll::Ready(Err(_))) || end {
            self.stdout = None;
        }
        total > 0
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.finish();
    }
}

/// Adds `read` to the line being collected, and leaves the newest complete line in `last`.
fn take_lines(buffer: &mut Vec<u8>, skipping: &mut bool, read: &[u8], last: &mut Option<Output>) {
    for piece in read.split_inclusive(|b| *b == b'\n') {
        let complete = piece.ends_with(b"\n");
        let text = piece.strip_suffix(b"\n").unwrap_or(piece);
        if !*skipping && buffer.len() + text.len() <= MAX_OUTPUT {
            buffer.extend_from_slice(text);
        } else {
            *skipping = true;
        }
        if complete {
            if !std::mem::take(skipping) {
                *last = Some(Output::of_line(buffer));
            }
            buffer.clear();
        }
    }
}

/// Why a run failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// What the system said of it.
    Start(String),
    /// After so many seconds.
    Timeout(u64),
    /// A script that keeps running did not.
    Ended,
    Status(i32),
    Signal(i32),
}

impl Failure {
    /// What the tooltip of the script `name` says.
    pub fn tooltip(&self, name: &str, words: &Words) -> String {
        let name = ("name", name);
        match self {
            Self::Start(reason) => words.fill(Key::FailedStart, &[name, ("reason", reason)]),
            Self::Timeout(seconds) => words.fill(
                Key::FailedTimeout,
                &[name, ("seconds", &seconds.to_string())],
            ),
            Self::Ended => words.fill(Key::FailedEnded, &[name]),
            Self::Status(code) => {
                words.fill(Key::FailedStatus, &[name, ("code", &code.to_string())])
            }
            Self::Signal(signal) => {
                words.fill(Key::FailedSignal, &[name, ("signal", &signal.to_string())])
            }
        }
    }
}

struct Runner {
    spec: Spec,
    running: Option<Running>,
    /// Until the next start; `None` with `running` none means now.
    wait: Option<Sleep>,
    /// Of a script that keeps running, and doubles while it keeps ending.
    backoff: Duration,
    output: Option<Output>,
    /// Why the last run failed.
    failed: Option<Failure>,
}

impl Runner {
    fn new(spec: Spec) -> Self {
        Self {
            spec,
            running: None,
            wait: None,
            backoff: Duration::from_secs(1),
            output: None,
            failed: None,
        }
    }

    fn start(
        &mut self,
        runtime: &Runtime<Shared>,
        children: &Rc<RefCell<Children>>,
    ) -> io::Result<()> {
        let mut command = Command::new("sh");
        command
            .args(["-c", GUARD, "specbar-script", &self.spec.exec])
            .envs(
                self.spec
                    .environment
                    .iter()
                    .map(|(name, value)| (name, value)),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .process_group(0);
        let mut child = command.spawn()?;
        let started = (|| {
            let pid = Pid::from_raw(child.id().cast_signed()).ok_or(io::ErrorKind::Other)?;
            let exited = pidfd_open(pid, PidfdFlags::empty())?;
            let stdout = child.stdout.take().ok_or(io::ErrorKind::Other)?;
            rustix::io::ioctl_fionbio(&stdout, true)?;
            Ok::<_, io::Error>((
                AsyncIo::new(runtime, exited)?,
                AsyncIo::new(runtime, stdout)?,
            ))
        })();
        match started {
            Ok((exited, stdout)) => {
                let deadline = self
                    .spec
                    .interval
                    .map(|_| Box::pin(runtime.sleep(self.spec.timeout)) as Sleep);
                self.running = Some(Running {
                    child: Some(child),
                    children: Rc::clone(children),
                    exited,
                    stdout: Some(stdout),
                    buffer: Vec::new(),
                    skipping: false,
                    pace: None,
                    deadline,
                    since: Instant::now(),
                });
                Ok(())
            }
            Err(e) => {
                // Its input closes with it, so the guard kills the rest.
                let _ = child.kill();
                let _ = child.wait();
                Err(e)
            }
        }
    }

    /// Drives the run that is on, or the wait for the next. True if what is shown changed.
    fn poll(
        &mut self,
        cx: &mut Context<'_>,
        runtime: &Runtime<Shared>,
        children: &Rc<RefCell<Children>>,
    ) -> bool {
        let before = (self.output.clone(), self.failed.clone());
        loop {
            if self.running.is_some() {
                if !self.drive(cx, runtime) {
                    break;
                }
                continue;
            }
            if let Some(wait) = &mut self.wait {
                if wait.as_mut().poll(cx).is_pending() {
                    break;
                }
                self.wait = None;
            }
            if let Err(e) = self.start(runtime, children) {
                let why = Failure::Start(e.to_string());
                self.ended(runtime, Some(why), Duration::ZERO);
            }
        }
        before != (self.output.clone(), self.failed.clone())
    }

    /// True once the run is over and there may be something else to do.
    fn drive(&mut self, cx: &mut Context<'_>, runtime: &Runtime<Shared>) -> bool {
        let lasting = self.spec.interval.is_none();
        let Some(running) = &mut self.running else {
            return false;
        };
        let paced = running
            .pace
            .as_mut()
            .is_some_and(|pace| pace.as_mut().poll(cx).is_pending());
        if !paced {
            running.pace = None;
            let mut line = None;
            if running.read(cx, lasting.then_some(&mut line)) {
                if let Some(line) = line {
                    self.output = Some(line);
                    self.failed = None;
                }
                let mut pace = Box::pin(runtime.sleep(PACE)) as Sleep;
                // Registers the wake-up.
                let _ = pace.as_mut().poll(cx);
                running.pace = Some(pace);
            }
        }
        let over = running.exited.poll_read_with(cx, |fd| {
            let ended = rustix::process::waitid(
                rustix::process::WaitId::PidFd(std::os::fd::AsFd::as_fd(fd)),
                rustix::process::WaitIdOptions::EXITED
                    | rustix::process::WaitIdOptions::NOWAIT
                    | rustix::process::WaitIdOptions::NOHANG,
            )?;
            match ended {
                Some(_) => Ok(()),
                None => Err(io::ErrorKind::WouldBlock.into()),
            }
        });
        let timed_out = running
            .deadline
            .as_mut()
            .is_some_and(|d| d.as_mut().poll(cx).is_ready());
        if over.is_pending() && !timed_out {
            return false;
        }
        // The last of what it wrote; more than one read of a flood is of no account.
        let mut line = None;
        running.read(cx, lasting.then_some(&mut line));
        if let Some(line) = line {
            self.output = Some(line);
        }
        let ran = running.since.elapsed();
        let buffer = std::mem::take(&mut running.buffer);
        // What it may have left in the background goes with it.
        let status = running.finish();
        self.running = None;
        let why = if over.is_pending() {
            Some(Failure::Timeout(self.spec.timeout.as_secs()))
        } else {
            status.and_then(failure)
        };
        if !lasting && why.is_none() {
            self.output = Some(Output::of_run(&buffer));
        }
        self.ended(runtime, why, ran);
        true
    }

    /// Notes how the run ended and sets the wait for the next.
    fn ended(&mut self, runtime: &Runtime<Shared>, why: Option<Failure>, ran: Duration) {
        let wait = match self.spec.interval {
            Some(interval) => {
                self.failed = why;
                interval
            }
            None => {
                self.failed = Some(why.unwrap_or(Failure::Ended));
                if ran >= MAX_BACKOFF {
                    self.backoff = Duration::from_secs(1);
                }
                let wait = self.backoff;
                self.backoff = (wait * 2).min(MAX_BACKOFF);
                wait
            }
        };
        self.wait = Some(Box::pin(runtime.sleep(wait)));
    }
}

/// Why `status` is that of a failure.
fn failure(status: ExitStatus) -> Option<Failure> {
    match (status.code(), status.signal()) {
        (Some(0), _) => None,
        (Some(code), _) => Some(Failure::Status(code)),
        (None, Some(signal)) => Some(Failure::Signal(signal)),
        (None, None) => Some(Failure::Ended),
    }
}

/// Every script that some bar shows, by name.
pub struct Scripts {
    runtime: Runtime<Shared>,
    children: Rc<RefCell<Children>>,
    runners: BTreeMap<String, Runner>,
    changed: bool,
}

impl Scripts {
    pub fn new(runtime: &Runtime<Shared>, children: Rc<RefCell<Children>>) -> Self {
        Self {
            runtime: runtime.clone(),
            children,
            runners: BTreeMap::new(),
            changed: false,
        }
    }

    /// Runs `wanted` and nothing else. A script whose [`Spec`] stays keeps running; a new one
    /// starts at the next [`Self::poll`], which the caller must bring about.
    pub fn set(&mut self, wanted: BTreeMap<String, Spec>) {
        let before = self.runners.len();
        self.runners
            .retain(|name, runner| wanted.get(name) == Some(&runner.spec));
        self.changed |= self.runners.len() != before;
        for (name, spec) in wanted {
            self.runners.entry(name).or_insert_with(|| {
                self.changed = true;
                Runner::new(spec)
            });
        }
    }

    /// Ready when what a script shows has changed.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let mut changed = std::mem::take(&mut self.changed);
        for runner in self.runners.values_mut() {
            changed |= runner.poll(cx, &self.runtime, &self.children);
        }
        if changed {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }

    /// What the script last said, and why it last failed.
    pub fn state(&self, name: &str) -> (Option<&Output>, Option<&Failure>) {
        match self.runners.get(name) {
            Some(runner) => (runner.output.as_ref(), runner.failed.as_ref()),
            None => (None, None),
        }
    }

    /// Runs a script with an interval again soon, as after a click that changed what it reports.
    pub fn poke(&mut self, name: &str) -> bool {
        let Some(runner) = self.runners.get_mut(name) else {
            return false;
        };
        let poked = runner.spec.interval.is_some() && runner.running.is_none();
        if poked {
            runner.wait = Some(Box::pin(self.runtime.sleep(AFTER_CLICK)));
        }
        poked
    }
}

#[cfg(test)]
mod failure_tests {
    use super::*;

    #[test]
    fn a_failure_is_said_in_the_bars_language() {
        let english = Words::english();
        assert_eq!(
            Failure::Status(3).tooltip("s", &english),
            "script s ended with status 3"
        );
        assert_eq!(
            Failure::Timeout(10).tooltip("s", &english),
            "script s did not end within 10 s"
        );
        let german = Words::choose("de", |_| None);
        // A name or a reason with braces stays as it is.
        assert_eq!(
            Failure::Start("{name}".to_owned()).tooltip("{reason}", &german),
            "Skript {reason} kann nicht ausgeführt werden: {name}"
        );
    }
}
