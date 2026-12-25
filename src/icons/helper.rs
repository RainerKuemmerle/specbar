//! Renders an SVG that some program named in a process of its own. A small file can take hours and
//! any amount of memory to draw, by references that multiply, and a thread can neither be stopped
//! nor held to a limit. The process is this program once more: it gets the file's content as its
//! standard input, bounds itself and answers with pixels. See `specs/032-review/`.

use std::io::{Read, Seek, Write};
use std::os::fd::AsFd;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{MemfdFlags, memfd_create};
use rustix::process::{Resource, Rlimit, Signal, setrlimit};

use super::decode;

/// Set for the helper: the size in pixels, and `symbolic` for such an icon.
const MARK: &str = "SPECBAR_SVG";
/// Seconds of processor time. An icon takes some milliseconds.
const CPU: u64 = 1;
/// How long the bar waits, more than that as the computer may be busy.
const PATIENCE: Duration = Duration::from_secs(2);
/// Bytes of address space, of which the stack for deep nesting is a part.
const MEMORY: u64 = 512 << 20;
/// The bar stands still while it waits. Of its time, this part at most goes to that, but for
/// what is waited for at once: more is not drawn.
const SHARE: u32 = 10;
const AT_ONCE: Duration = Duration::from_secs(5);

/// Does the helper's work, if this process is one, and returns the status to end with.
pub fn serve() -> Option<ExitCode> {
    let task = std::env::var(MARK).ok()?;
    Some(match work(&task) {
        Some(()) => ExitCode::SUCCESS,
        None => ExitCode::FAILURE,
    })
}

fn work(task: &str) -> Option<()> {
    for (resource, limit, most) in [
        (Resource::As, MEMORY, MEMORY),
        // Told apart from any other end by SIGXCPU, which the lower limit sends.
        (Resource::Cpu, CPU, CPU + 1),
        (Resource::Core, 0, 0),
        // It writes to a pipe only.
        (Resource::Fsize, 0, 0),
    ] {
        let limit = Rlimit {
            current: Some(limit),
            maximum: Some(most),
        };
        setrlimit(resource, limit).ok()?;
    }
    let (px, kind) = task.split_once(' ').unwrap_or((task, ""));
    let px = px.parse().ok().filter(|px| *px <= super::MAX_PIXELS)?;
    let mut data = Vec::new();
    std::io::stdin()
        .take(decode::MAX_SVG + 1)
        .read_to_end(&mut data)
        .ok()?;
    let rgba = decode::svg(&data, px, kind == "symbolic").ok()?;
    std::io::stdout().write_all(&rgba).ok()
}

/// Starts the helpers of a bar, one at a time.
pub struct Helper {
    program: PathBuf,
    /// What has been waited for beyond the share, as of `at`.
    debt: Duration,
    at: Instant,
}

impl Default for Helper {
    /// With the program that runs, also after its file has been replaced.
    fn default() -> Self {
        Self::new("/proc/self/exe".into())
    }
}

impl Helper {
    /// With `program`, whose `main` calls [`serve`] first.
    pub fn new(program: PathBuf) -> Self {
        Self {
            program,
            debt: Duration::ZERO,
            at: Instant::now(),
        }
    }

    /// The SVG `data` as a square of `px` pixels of straight RGBA. Waits for it.
    pub fn render(&mut self, data: &[u8], px: u32, symbolic: bool) -> Result<Vec<u8>, String> {
        let since = Instant::now();
        self.debt = self
            .debt
            .saturating_sub(since.duration_since(self.at) / SHARE);
        self.at = since;
        if self.debt >= AT_ONCE {
            return Err("not drawn, as others took too long".to_owned());
        }
        let drawn = self.draw(data, px, symbolic, since);
        self.debt += since.elapsed();
        drawn
    }

    fn draw(
        &self,
        data: &[u8],
        px: u32,
        symbolic: bool,
        since: Instant,
    ) -> Result<Vec<u8>, String> {
        let failed = |e: std::io::Error| format!("cannot render: {e}");
        // A file in memory, as writing to a pipe could block.
        let mut input = memfd_create("specbar-svg", MemfdFlags::CLOEXEC)
            .map(std::fs::File::from)
            .map_err(|e| failed(e.into()))?;
        input.write_all(data).map_err(failed)?;
        input.rewind().map_err(failed)?;
        let mut child = Command::new(&self.program)
            .arg0("specbar-svg")
            .env_clear()
            .env(
                MARK,
                format!("{px}{}", if symbolic { " symbolic" } else { "" }),
            )
            .current_dir("/")
            .stdin(input)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(failed)?;
        let size = px as usize * px as usize * 4;
        let mut rgba = Vec::with_capacity(size);
        let mut late = false;
        if let Some(mut output) = child.stdout.take() {
            while rgba.len() <= size {
                let left = PATIENCE.saturating_sub(since.elapsed());
                let left = Timespec {
                    tv_sec: left.as_secs().cast_signed(),
                    tv_nsec: left.subsec_nanos().into(),
                };
                let mut ready = [PollFd::from_borrowed_fd(output.as_fd(), PollFlags::IN)];
                match poll(&mut ready, Some(&left)) {
                    Ok(0) => {
                        late = true;
                        break;
                    }
                    Ok(_) => {}
                    Err(rustix::io::Errno::INTR) => continue,
                    Err(_) => break,
                }
                let mut chunk = [0; 16 << 10];
                match output.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => rgba.extend_from_slice(&chunk[..count]),
                }
            }
        }
        // It has closed its output, or is not waited for any longer.
        let _ = child.kill();
        let ended = child.wait().ok().and_then(|status| status.signal());
        if late || ended == Some(Signal::XCPU.as_raw()) {
            return Err("takes too long to draw".to_owned());
        }
        if rgba.len() != size {
            return Err("cannot be drawn".to_owned());
        }
        Ok(rgba)
    }
}
