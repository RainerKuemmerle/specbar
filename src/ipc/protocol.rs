//! Frames and messages of the IPC. Everything received is untrusted: bounded, typed, and rejected
//! without a panic. Unknown fields and message types are ignored.

use std::collections::HashMap;
use std::fmt;

use serde::Deserialize;

const MAGIC: &[u8] = b"labwc-ipc";
/// Magic, payload length and type.
pub const HEADER: usize = MAGIC.len() + 8;
/// labwc queues no more than this for a client, so no larger message can arrive.
pub const MAX_PAYLOAD: usize = 4 << 20;

pub const SUBSCRIBE: u32 = 2;
pub const GET_TREE: u32 = 4;
pub const EVENT_WINDOW: u32 = 0x8000_0003;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Magic,
    TooLarge(usize),
    Json(String),
    Refused,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Magic => f.write_str("not a labwc IPC message"),
            Self::TooLarge(length) => write!(f, "a message of {length} bytes"),
            Self::Json(error) => write!(f, "malformed message: {error}"),
            Self::Refused => f.write_str("the subscription was refused"),
        }
    }
}

/// A message, header and all, in host byte order.
pub fn frame(kind: u32, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    let mut frame = MAGIC.to_vec();
    frame.extend(length.to_ne_bytes());
    frame.extend(kind.to_ne_bytes());
    frame.extend_from_slice(payload);
    frame
}

/// Cuts the received bytes into messages.
#[derive(Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    /// Bytes of `buffer` already handed out.
    taken: usize,
}

impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.drain(..self.taken);
        self.taken = 0;
        // Do not keep the room of a large tree around.
        if self.buffer.capacity() > 1 << 16 && self.buffer.len() + bytes.len() < 1 << 16 {
            self.buffer.shrink_to(1 << 16);
        }
        self.buffer.extend_from_slice(bytes);
    }

    /// The next complete message: its type and payload. The header is checked as soon as it is
    /// there, before its payload is kept.
    pub fn message(&mut self) -> Result<Option<(u32, &[u8])>, Error> {
        let rest = &self.buffer[self.taken..];
        let start = rest.len().min(MAGIC.len());
        if rest[..start] != MAGIC[..start] {
            return Err(Error::Magic);
        }
        let Some(header) = rest.get(..HEADER) else {
            return Ok(None);
        };
        let word = |at: usize| {
            u32::from_ne_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]])
        };
        let length = word(MAGIC.len()) as usize;
        if length > MAX_PAYLOAD {
            return Err(Error::TooLarge(length));
        }
        let kind = word(MAGIC.len() + 4);
        let Some(payload) = rest.get(HEADER..HEADER + length) else {
            return Ok(None);
        };
        self.taken += HEADER + length;
        Ok(Some((kind, payload)))
    }
}

fn json<'a, T: Deserialize<'a>>(payload: &'a [u8]) -> Result<T, Error> {
    serde_json::from_slice(payload).map_err(|e| Error::Json(e.to_string()))
}

/// The reply to `SUBSCRIBE`.
pub fn subscribed(payload: &[u8]) -> Result<(), Error> {
    #[derive(Deserialize)]
    struct Reply {
        success: bool,
    }
    match json::<Reply>(payload)? {
        Reply { success: true } => Ok(()),
        Reply { success: false } => Err(Error::Refused),
    }
}

/// Where a window of this process is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// The workspace's name, and how many of the same name come before it.
    pub workspace: (String, usize),
    /// Shown on all workspaces.
    pub sticky: bool,
}

/// What the bar needs of the reply to `GET_TREE`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Tree {
    /// By the object id of this process's toplevel handle.
    pub windows: HashMap<u32, Placed>,
    /// Some window is listed, whoever's handles it has.
    pub any_window: bool,
}

#[derive(Deserialize)]
struct Root {
    nodes: Vec<Output>,
}

#[derive(Deserialize)]
struct Output {
    nodes: Vec<Workspace>,
}

#[derive(Deserialize)]
struct Workspace {
    name: String,
    floating_nodes: Vec<Window>,
}

#[derive(Deserialize)]
struct Window {
    #[serde(default)]
    handles: Vec<Handle>,
    #[serde(default)]
    sticky: bool,
}

#[derive(Deserialize)]
struct Handle {
    pid: i64,
    id: u32,
}

/// Parses a tree, keeping the handles of `pid`. Every output repeats the workspaces.
pub fn tree(payload: &[u8], pid: u32) -> Result<Tree, Error> {
    let root: Root = json(payload)?;
    let mut tree = Tree::default();
    for output in root.nodes {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for workspace in &output.nodes {
            let before = seen.entry(&workspace.name).or_default();
            let nth = *before;
            *before += 1;
            for window in &workspace.floating_nodes {
                tree.any_window = true;
                for handle in &window.handles {
                    if handle.pid == i64::from(pid) {
                        tree.windows.entry(handle.id).or_insert_with(|| Placed {
                            workspace: (workspace.name.clone(), nth),
                            sticky: window.sticky,
                        });
                    }
                }
            }
        }
    }
    Ok(tree)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A window's handles as (pid, id), and whether it is sticky.
    type Listed<'a> = (&'a [(u32, u32)], bool);

    /// A tree with one output.
    pub(crate) fn tree_json(workspaces: &[(&str, &[Listed])]) -> String {
        let workspaces: Vec<String> = workspaces
            .iter()
            .map(|(name, windows)| {
                let windows: Vec<String> = windows
                    .iter()
                    .map(|(handles, sticky)| {
                        let handles: Vec<String> = handles
                            .iter()
                            .map(|(pid, id)| format!(r#"{{"pid":{pid},"id":{id}}}"#))
                            .collect();
                        format!(
                            r#"{{"type":"floating_con","name":"t","sticky":{sticky},"handles":[{}]}}"#,
                            handles.join(",")
                        )
                    })
                    .collect();
                format!(
                    r#"{{"type":"workspace","name":"{name}","floating_nodes":[{}]}}"#,
                    windows.join(",")
                )
            })
            .collect();
        format!(
            r#"{{"type":"root","name":"root","nodes":[{{"type":"output","name":"O","nodes":[{}]}}]}}"#,
            workspaces.join(",")
        )
    }

    fn decode(bytes: &[u8]) -> Result<Vec<(u32, Vec<u8>)>, Error> {
        let mut decoder = Decoder::default();
        let mut messages = Vec::new();
        // a byte at a time: every split is met
        for byte in bytes {
            decoder.push(&[*byte]);
            while let Some((kind, payload)) = decoder.message()? {
                messages.push((kind, payload.to_vec()));
            }
        }
        Ok(messages)
    }

    #[test]
    fn frames_are_cut_from_any_split() {
        let mut bytes = frame(SUBSCRIBE, b"{}");
        bytes.extend(frame(EVENT_WINDOW, b""));
        assert_eq!(bytes.len(), 2 * HEADER + 2);
        assert_eq!(
            decode(&bytes).unwrap(),
            [(SUBSCRIBE, b"{}".to_vec()), (EVENT_WINDOW, vec![])]
        );
        // a truncated one yields nothing
        assert_eq!(decode(&frame(GET_TREE, b"abc")[..HEADER + 2]), Ok(vec![]));
    }

    #[test]
    fn wrong_magic_and_huge_lengths_are_rejected_early() {
        assert_eq!(decode(b"i3-ipc\0\0\0"), Err(Error::Magic));
        assert_eq!(decode(b"l"), Ok(vec![]));
        assert_eq!(decode(b"labwc-ipX"), Err(Error::Magic));
        let mut header = frame(GET_TREE, b"");
        header[9..13].copy_from_slice(&(MAX_PAYLOAD as u32 + 1).to_ne_bytes());
        assert_eq!(decode(&header), Err(Error::TooLarge(MAX_PAYLOAD + 1)));
        header[9..13].copy_from_slice(&u32::MAX.to_ne_bytes());
        assert!(decode(&header).is_err());
        // the largest is taken
        let large = frame(GET_TREE, &vec![b' '; MAX_PAYLOAD]);
        let mut decoder = Decoder::default();
        decoder.push(&large);
        assert_eq!(decoder.message().unwrap().unwrap().1.len(), MAX_PAYLOAD);
        decoder.push(b"l");
        assert!(decoder.buffer.capacity() <= 1 << 17);
    }

    #[test]
    fn the_subscription_reply() {
        assert_eq!(subscribed(br#"{"success": true, "more": 1}"#), Ok(()));
        assert_eq!(subscribed(br#"{"success": false}"#), Err(Error::Refused));
        for bad in [&b"[]"[..], b"{}", b"{\"success\": 1}", b"", b"\xff"] {
            assert!(matches!(subscribed(bad), Err(Error::Json(_))), "{bad:?}");
        }
    }

    #[test]
    fn only_handles_of_this_process_count() {
        let text = tree_json(&[
            ("1", &[(&[(7, 100), (8, 200)], false)]),
            ("x", &[(&[(8, 201)], true)]),
            ("x", &[(&[(7, 101)], false), (&[], false)]),
        ]);
        let found = tree(text.as_bytes(), 7).unwrap();
        assert!(found.any_window);
        let mut windows: Vec<_> = found.windows.into_iter().collect();
        windows.sort_by_key(|w| w.0);
        let placed = |name: &str, nth, sticky| Placed {
            workspace: (name.to_owned(), nth),
            sticky,
        };
        assert_eq!(
            windows,
            [(100, placed("1", 0, false)), (101, placed("x", 1, false))]
        );
        let other = tree(text.as_bytes(), 8).unwrap();
        assert_eq!(other.windows[&201], placed("x", 0, true));
    }

    #[test]
    fn outputs_repeat_the_workspaces() {
        let one = tree_json(&[("a", &[(&[(1, 5)], false)]), ("a", &[])]);
        let output = &one[one.find(r#"{"type":"output""#).unwrap()..one.len() - 2];
        let two = format!(r#"{{"nodes":[{output},{output}]}}"#);
        let found = tree(two.as_bytes(), 1).unwrap();
        assert_eq!(found.windows[&5].workspace, ("a".to_owned(), 0));
    }

    #[test]
    fn unknown_fields_are_ignored_and_wrong_types_rejected() {
        let extra = r#"{"new":1,"nodes":[{"rect":{},"nodes":[{"name":"1","num":1,"floating_nodes":
            [{"app_id":"a","nodes":[1]}]}]}]}"#;
        let found = tree(extra.as_bytes(), 1).unwrap();
        assert!(found.any_window && found.windows.is_empty());
        assert_eq!(tree(br#"{"nodes":[]}"#, 1), Ok(Tree::default()));
        let deep = "[".repeat(100_000);
        for bad in [
            "",
            "null",
            "{}",
            "{\"nodes\":{}}",
            "{\"nodes\":[1]}",
            r#"{"nodes":[{"nodes":[{"name":1,"floating_nodes":[]}]}]}"#,
            r#"{"nodes":[{"nodes":[{"name":"1","floating_nodes":[{"sticky":"no"}]}]}]}"#,
            r#"{"nodes":[{"nodes":[{"name":"1","floating_nodes":[{"handles":[{"pid":1,"id":-1}]}]}]}]}"#,
            r#"{"nodes":[{"nodes":[{"name":"1","floating_nodes":[{"handles":[{"pid":1,"id":4294967296}]}]}]}]}"#,
            "{\"nodes\":[",
            &deep,
            &format!("{{\"x\":{deep}"),
        ] {
            assert!(tree(bad.as_bytes(), 1).is_err(), "{bad:.60}");
        }
    }
}
