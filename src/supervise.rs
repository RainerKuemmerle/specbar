//! Starts the bar again after a crash. The process that was started stays small: it runs the same
//! program once more as the bar, waits, and passes signals on. See `specs/018-comfort/`.

use std::env;
use std::future::poll_fn;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::pin::pin;
use std::process::{Child, Command, ExitStatus};
use std::task::Poll;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal as Kill, getppid, kill_process};
use zruntime::SharedRuntime;
use zruntime::signal::{Signal, Signals};

/// Set for the bar, to the process that supervises it.
const MARK: &str = "SPECBAR_SUPERVISOR";
/// At most this many restarts within [`WINDOW`].
const MAX_RESTARTS: usize = 3;
const WINDOW: Duration = Duration::from_secs(60);
/// Between a crash and the next start.
const PAUSE: Duration = Duration::from_secs(1);
/// What a panic ends a process with.
const PANIC: i32 = 101;
/// How long a bar that cannot be supervised any more has to end, before it is killed.
const GRACE: Duration = Duration::from_secs(2);

/// Whether this process is the bar that a supervisor has started. If so, it gets SIGTERM should
/// the supervisor die first.
pub fn is_bar() -> bool {
    // A program that the bar has started inherits the mark, but has another parent.
    let parent = env::var(MARK)
        .ok()
        .and_then(|v| v.parse().ok())
        .and_then(Pid::from_raw);
    if parent.is_none() || getppid() != parent {
        return false;
    }
    if let Err(e) = rustix::process::set_parent_process_death_signal(Some(Kill::TERM)) {
        eprintln!("specbar: cannot ask to end with the supervisor: {e}");
    }
    true
}

/// Whether `status` is that of a crash: a panic, a fault, or a kill, as for lack of memory.
/// Every other end is meant: a clean one, an error that was reported, or a request to stop.
fn crashed(status: ExitStatus) -> bool {
    let faults = [
        Kill::ILL,
        Kill::TRAP,
        Kill::ABORT,
        Kill::BUS,
        Kill::FPE,
        Kill::KILL,
        Kill::SEGV,
        Kill::SYS,
    ];
    status.code() == Some(PANIC)
        || status
            .signal()
            .is_some_and(|n| faults.iter().any(|f| f.as_raw() == n))
}

/// The status to end with for that of the bar, as a shell would say it.
fn code(status: ExitStatus) -> u8 {
    let code = status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal));
    code.and_then(|c| u8::try_from(c).ok()).unwrap_or(1)
}

/// When the last restarts were.
#[derive(Default)]
struct Restarts(Vec<Instant>);

impl Restarts {
    /// Whether one more is allowed `now`.
    fn allow(&mut self, now: Instant) -> bool {
        self.0.retain(|at| now.duration_since(*at) < WINDOW);
        let allowed = self.0.len() < MAX_RESTARTS;
        if allowed {
            self.0.push(now);
        }
        allowed
    }
}

/// This program with the same arguments, marked as the bar.
fn start() -> std::io::Result<Child> {
    let mut args = env::args_os();
    let name = args.next().unwrap_or_else(|| "specbar".into());
    let args: Vec<_> = args.collect();
    let spawn = |program: &std::path::Path| {
        Command::new(program)
            .arg0(&name)
            .args(&args)
            .env(MARK, std::process::id().to_string())
            .spawn()
    };
    // By its path, so that the process is called as this one is, and a restart after an upgrade
    // runs the new one.
    env::current_exe()
        .and_then(|program| spawn(&program))
        .or_else(|_| spawn("/proc/self/exe".as_ref()))
}

/// Runs the bar until it ends for good, and returns the status to end with. `None` if it cannot
/// be supervised, which is reported; no bar is running then, so the caller may become it.
pub fn run() -> Option<u8> {
    // Out here, so that they are known whatever fails.
    let mut child = None;
    let mut asked_to_end = false;
    let ran = zruntime::block_on(async {
        let runtime = SharedRuntime::current()?;
        // Before the bar is started, so that no signal is lost.
        let mut signals = Signals::new(
            &runtime,
            [Signal::Terminate, Signal::Interrupt, Signal::Child],
        )?;
        let mut restarts = Restarts::default();
        let child = child.insert(start()?);
        loop {
            let status = loop {
                if let Some(status) = child.try_wait()? {
                    break status;
                }
                let signal = match signals.recv().await? {
                    Signal::Interrupt => Kill::INT,
                    Signal::Terminate => Kill::TERM,
                    _ => continue,
                };
                asked_to_end = true;
                // It is not reaped yet, so the number is still its own.
                if let Some(pid) = Pid::from_raw(child.id().cast_signed()) {
                    let _ = kill_process(pid, signal);
                }
            };
            if asked_to_end {
                // Also if the signal came before the bar was ready for it.
                let asked = [Kill::INT, Kill::TERM].map(Kill::as_raw);
                let as_asked = status.signal().is_some_and(|n| asked.contains(&n));
                return Ok(if as_asked { 0 } else { code(status) });
            }
            if !crashed(status) {
                return Ok(code(status));
            }
            if !restarts.allow(Instant::now()) {
                eprintln!("specbar: crashed ({status}), too often; giving up");
                return Ok(code(status));
            }
            eprintln!("specbar: crashed ({status}); starting it again");
            let mut pause = pin!(runtime.sleep(PAUSE));
            loop {
                let mut signal = pin!(signals.recv());
                let next = poll_fn(|cx| {
                    if let Poll::Ready(signal) = signal.as_mut().poll(cx) {
                        return Poll::Ready(Some(signal));
                    }
                    pause.as_mut().poll(cx).map(|()| None)
                })
                .await;
                match next.transpose()? {
                    None => break,
                    // Of the bar that has ended.
                    Some(Signal::Child) => {}
                    Some(_) => return Ok(0),
                }
            }
            *child = start()?;
        }
    });
    match ran {
        Ok(status) => Some(status),
        Err(e) => {
            let e: std::io::Error = e;
            eprintln!("specbar: cannot restart after a crash: {e}");
            // Never two bars: what was started ends before this process may become one.
            if let Some(child) = child {
                end(child, GRACE);
            }
            asked_to_end.then_some(0)
        }
    }
}

/// Ends the bar that was started, if it still runs, and reaps it.
fn end(mut child: Child, grace: Duration) {
    let until = Instant::now() + grace;
    // Also if asking for its status fails: then it is killed below.
    if let Ok(Some(_)) = child.try_wait() {
        return;
    }
    if let Some(pid) = Pid::from_raw(child.id().cast_signed()) {
        let _ = kill_process(pid, Kill::TERM);
    }
    while Instant::now() < until {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        // There is no loop to wait in any more, and nothing else to serve.
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panics_and_faults_are_crashes_and_nothing_else_is() {
        // The raw form: the status in the high byte, or the signal in the low one.
        let exited = |code: i32| ExitStatus::from_raw(code << 8);
        let killed = ExitStatus::from_raw;
        for status in [exited(101), killed(6), killed(9), killed(11), killed(7)] {
            assert!(crashed(status), "{status}");
        }
        for status in [
            exited(0),
            exited(1),
            exited(2),
            killed(1),
            killed(2),
            killed(15),
        ] {
            assert!(!crashed(status), "{status}");
        }
        assert_eq!((code(exited(2)), code(killed(11))), (2, 139));
    }

    #[test]
    fn only_so_many_restarts_within_the_window() {
        let mut restarts = Restarts::default();
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        assert!([0, 1, 2].iter().all(|s| restarts.allow(at(*s))));
        assert!(!restarts.allow(at(3)));
        assert!(!restarts.allow(at(59)));
        assert!(restarts.allow(at(60)));
        assert!(!restarts.allow(at(60)));
        assert!(restarts.allow(at(120)));
    }

    #[test]
    fn a_bar_that_cannot_be_supervised_is_ended() {
        let gone = |script: &str| {
            let child = Command::new("sh").args(["-c", script]).spawn().unwrap();
            let pid = Pid::from_raw(child.id().cast_signed()).unwrap();
            // Long enough for the trap to be set.
            std::thread::sleep(Duration::from_millis(100));
            end(child, Duration::from_millis(200));
            // Ended and reaped: there is no such process.
            assert!(rustix::process::test_kill_process(pid).is_err(), "{script}");
        };
        gone("exec sleep 30");
        gone("trap '' TERM; exec sleep 30");
    }
}
