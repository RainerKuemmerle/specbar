//! A labwc IPC played by hand.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

pub const OK: &str = r#"{"success": true}"#;

pub struct Ipc {
    pub listener: UnixListener,
    pub peer: Option<UnixStream>,
    /// The bar's process.
    pub pid: u32,
}

/// A window of the tree: its handle, its workspace and whether it is sticky.
pub type Listed = (u32, usize, bool);

impl Ipc {
    pub fn accept(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        let peer = loop {
            if let Ok((peer, _)) = self.listener.accept() {
                break peer;
            }
            assert!(Instant::now() < deadline, "no connection");
            std::thread::sleep(Duration::from_millis(5));
        };
        peer.set_nonblocking(false).unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        self.peer = Some(peer);
    }

    pub fn peer(&mut self) -> &mut UnixStream {
        self.peer.as_mut().unwrap()
    }

    pub fn send(&mut self, kind: u32, payload: &str) {
        let mut message = b"labwc-ipc".to_vec();
        message.extend((payload.len() as u32).to_ne_bytes());
        message.extend(kind.to_ne_bytes());
        message.extend(payload.as_bytes());
        self.peer().write_all(&message).unwrap();
    }

    /// The type of the next request.
    pub fn request(&mut self) -> u32 {
        self.message().0
    }

    /// The type and payload of the next request.
    pub fn message(&mut self) -> (u32, String) {
        let mut header = [0; 17];
        self.peer().read_exact(&mut header).unwrap();
        let length = u32::from_ne_bytes(header[9..13].try_into().unwrap());
        let mut payload = vec![0; length as usize];
        self.peer().read_exact(&mut payload).unwrap();
        (
            u32::from_ne_bytes(header[13..].try_into().unwrap()),
            String::from_utf8(payload).unwrap(),
        )
    }

    /// The requests that are there to be read.
    pub fn sent(&mut self) -> Vec<(u32, String)> {
        let mut sent = Vec::new();
        loop {
            self.peer().set_nonblocking(true).unwrap();
            let more = self.peer().peek_more();
            self.peer().set_nonblocking(false).unwrap();
            if !more {
                return sent;
            }
            sent.push(self.message());
        }
    }

    /// Reads the requests sent so far, and returns how many asked for the tree.
    pub fn asked(&mut self) -> usize {
        let mut trees = 0;
        loop {
            self.peer().set_nonblocking(true).unwrap();
            let more = self.peer().peek_more();
            self.peer().set_nonblocking(false).unwrap();
            if !more {
                return trees;
            }
            trees += usize::from(self.request() == 4);
        }
    }

    pub fn tree(&self, names: &[&str], windows: &[Listed]) -> String {
        let workspaces: Vec<String> = names
            .iter()
            .enumerate()
            .map(|(n, name)| {
                let windows: Vec<String> = windows
                    .iter()
                    .filter(|w| w.1 == n)
                    .map(|&(handle, _, sticky)| {
                        format!(
                            r#"{{"sticky":{sticky},"handles":[{{"pid":{},"id":{handle}}}]}}"#,
                            self.pid
                        )
                    })
                    .collect();
                format!(
                    r#"{{"name":"{name}","floating_nodes":[{}]}}"#,
                    windows.join(",")
                )
            })
            .collect();
        format!(r#"{{"nodes":[{{"nodes":[{}]}}]}}"#, workspaces.join(","))
    }

    pub fn reply(&mut self, names: &[&str], windows: &[Listed]) {
        let tree = self.tree(names, windows);
        self.send(4, &tree);
    }
}

trait PeekMore {
    fn peek_more(&self) -> bool;
}

impl PeekMore for UnixStream {
    fn peek_more(&self) -> bool {
        let mut byte = [0; 1];
        matches!(
            rustix::net::recv(self, &mut byte, rustix::net::RecvFlags::PEEK),
            Ok((1.., _))
        )
    }
}
