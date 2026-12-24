//! Writing what was copied to those that ask for it. Wayland's clipboard stays with the client
//! that owns it: each paste hands it a descriptor to write to. The other side may be slow, read
//! nothing or go away, so nothing here blocks, and both the number that wait and how long they
//! wait are bounded.

use std::future::Future;
use std::os::fd::OwnedFd;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use rustix::io::Errno;
use zruntime::{AsyncIo, Runtime, Shared};

/// More than this wait at once, and the oldest is given up.
const MAX_WAITING: usize = 8;
/// A reader that has not taken all by then is given up.
const DEADLINE: Duration = Duration::from_secs(5);

struct Send {
    pipe: AsyncIo<OwnedFd, Shared>,
    text: Vec<u8>,
    written: usize,
    deadline: Pin<Box<dyn Future<Output = ()>>>,
}

/// The writes that are not yet finished.
pub struct Sends {
    runtime: Runtime<Shared>,
    waiting: Vec<Send>,
}

/// Writes what goes. `Ready` when nothing is left to do, or nothing can be done.
fn write(pipe: &OwnedFd, text: &[u8], written: &mut usize) -> Poll<()> {
    while *written < text.len() {
        match rustix::io::write(pipe, &text[*written..]) {
            Ok(0) => return Poll::Ready(()),
            Ok(n) => *written += n,
            Err(Errno::INTR) => {}
            Err(Errno::AGAIN) => return Poll::Pending,
            // The reader has gone: `SIGPIPE` is ignored, as in every Rust program.
            Err(_) => return Poll::Ready(()),
        }
    }
    Poll::Ready(())
}

impl Sends {
    pub fn new(runtime: &Runtime<Shared>) -> Self {
        Self {
            runtime: runtime.clone(),
            waiting: Vec::new(),
        }
    }

    /// Writes `text` to `pipe` and closes it, now or, if it is full, as it is read. [`poll`]
    /// must be called afterwards to go on.
    ///
    /// [`poll`]: Self::poll
    pub fn send(&mut self, pipe: OwnedFd, text: Vec<u8>) {
        let nonblocking =
            fcntl_getfl(&pipe).and_then(|flags| fcntl_setfl(&pipe, flags | OFlags::NONBLOCK));
        if nonblocking.is_err() {
            return;
        }
        let mut written = 0;
        if write(&pipe, &text, &mut written).is_ready() {
            return;
        }
        // Only a pipe or a socket fills up, and those can be waited for.
        let Ok(pipe) = AsyncIo::new(&self.runtime, pipe) else {
            return;
        };
        if self.waiting.len() >= MAX_WAITING {
            self.waiting.remove(0);
        }
        self.waiting.push(Send {
            pipe,
            text,
            written,
            deadline: Box::pin(self.runtime.sleep(DEADLINE)),
        });
    }

    /// Goes on with the writes. `Ready` if one has ended.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        let before = self.waiting.len();
        self.waiting.retain_mut(|send| {
            if send.deadline.as_mut().poll(cx).is_ready() {
                return false;
            }
            let Send {
                pipe,
                text,
                written,
                ..
            } = send;
            let done = pipe.poll_write_with(cx, |pipe| match write(pipe, text, written) {
                Poll::Ready(()) => Ok(()),
                Poll::Pending => Err(std::io::ErrorKind::WouldBlock.into()),
            });
            done.is_pending()
        });
        if self.waiting.len() < before {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }

    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }
}

#[cfg(test)]
mod tests {
    use std::future::poll_fn;
    use std::io::Read;

    use zruntime::SharedRuntime;

    use super::*;

    /// More than a pipe holds.
    fn big() -> Vec<u8> {
        (0..1 << 20).map(|n| n as u8).collect()
    }

    async fn turn(sends: &mut Sends) {
        poll_fn(|cx| {
            let _ = sends.poll(cx);
            Poll::Ready(())
        })
        .await;
    }

    #[test]
    fn a_short_text_is_written_at_once() {
        zruntime::block_on(async {
            let mut sends = Sends::new(&SharedRuntime::current().unwrap());
            let (mut read, write) = std::io::pipe().unwrap();
            sends.send(write.into(), b"24.12.2026".to_vec());
            assert_eq!(sends.waiting(), 0);
            let mut got = String::new();
            read.read_to_string(&mut got).unwrap();
            assert_eq!(got, "24.12.2026");
        });
    }

    #[test]
    fn a_slow_reader_gets_all_of_it() {
        zruntime::block_on(async {
            let runtime = SharedRuntime::current().unwrap();
            let mut sends = Sends::new(&runtime);
            let (mut read, write) = std::io::pipe().unwrap();
            sends.send(write.into(), big());
            assert_eq!(sends.waiting(), 1);
            let reader = std::thread::spawn(move || {
                let mut got = Vec::new();
                read.read_to_end(&mut got).unwrap();
                got
            });
            poll_fn(|cx| {
                let _ = sends.poll(cx);
                if sends.waiting() == 0 {
                    Poll::Ready(())
                } else {
                    Poll::Pending
                }
            })
            .await;
            assert_eq!(reader.join().unwrap(), big());
        });
    }

    #[test]
    fn readers_that_hang_or_go_away_are_given_up() {
        zruntime::block_on(async {
            let runtime = SharedRuntime::current().unwrap();
            let mut sends = Sends::new(&runtime);
            // Gone before the write.
            let (read, write) = std::io::pipe().unwrap();
            drop(read);
            sends.send(write.into(), b"text".to_vec());
            assert_eq!(sends.waiting(), 0);
            // Gone while it waits.
            let (read, write) = std::io::pipe().unwrap();
            sends.send(write.into(), big());
            drop(read);
            poll_fn(|cx| sends.poll(cx)).await;
            assert_eq!(sends.waiting(), 0);
            // Hanging ones: no more than the bound are kept, each until its deadline.
            let mut readers = Vec::new();
            for _ in 0..MAX_WAITING + 3 {
                let (read, write) = std::io::pipe().unwrap();
                sends.send(write.into(), big());
                readers.push(read);
                turn(&mut sends).await;
            }
            assert_eq!(sends.waiting(), MAX_WAITING);
            // The one given up is closed: what it holds can be read to its end.
            let mut got = Vec::new();
            readers[0].read_to_end(&mut got).unwrap();
            assert!(got.len() < big().len());
            let start = std::time::Instant::now();
            while sends.waiting() > 0 {
                poll_fn(|cx| sends.poll(cx)).await;
            }
            assert!(start.elapsed() >= DEADLINE - Duration::from_secs(1));
        });
    }
}
