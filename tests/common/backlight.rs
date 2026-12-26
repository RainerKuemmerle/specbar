//! A made-up `/sys/class/backlight` and a made-up logind that writes to it.
#![allow(dead_code)] // each user takes its own part

use std::cell::RefCell;
use std::future::poll_fn;
use std::path::PathBuf;
use std::pin::Pin;

use zbus::export::futures_core::Stream;
use zbus::message::Type;
use zbus::{Connection, MessageStream};

/// A made-up `/sys/class/backlight`.
pub struct Sys(pub PathBuf);

impl Sys {
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("specbar-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn device(&self, name: &str, kind: &str, raw: u32, max: u32) {
        let dir = self.0.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("type"), format!("{kind}\n")).unwrap();
        std::fs::write(dir.join("max_brightness"), format!("{max}\n")).unwrap();
        std::fs::write(dir.join("brightness"), format!("{raw}\n")).unwrap();
        std::fs::write(dir.join("actual_brightness"), format!("{raw}\n")).unwrap();
    }

    pub fn set(&self, name: &str, raw: u32) {
        for file in ["brightness", "actual_brightness"] {
            std::fs::write(self.0.join(name).join(file), format!("{raw}\n")).unwrap();
        }
    }
}

impl Drop for Sys {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Answers `SetBrightness` as logind does, writing to the made-up directory. What was asked is
/// kept in `asked`; with `refuse` the answer is an error.
pub async fn logind(connection: &Connection, sys: &Sys, asked: &RefCell<Vec<u32>>, refuse: bool) {
    let mut stream = MessageStream::from(connection);
    loop {
        let next = poll_fn(|cx| Pin::new(&mut stream).poll_next(cx)).await;
        let Some(Ok(message)) = next else {
            // Gone with the bus.
            return;
        };
        let header = message.header();
        let ours = message.message_type() == Type::MethodCall
            && header
                .member()
                .is_some_and(|m| m.as_str() == "SetBrightness");
        if !ours {
            continue;
        }
        let (subsystem, name, raw): (String, String, u32) = message.body().deserialize().unwrap();
        assert_eq!(subsystem, "backlight");
        assert_eq!(
            header.path().unwrap().as_str(),
            "/org/freedesktop/login1/session/auto"
        );
        asked.borrow_mut().push(raw);
        if refuse {
            let name = "org.freedesktop.DBus.Error.AccessDenied";
            connection.reply_error(&header, name, &"no").await.unwrap();
        } else {
            sys.set(&name, raw);
            connection.reply(&header, &()).await.unwrap();
        }
    }
}
