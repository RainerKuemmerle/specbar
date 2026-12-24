//! A `dbus-daemon` of the tests' own, which only they talk to.
#![allow(dead_code)] // each test file uses its own part

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Bus {
    dir: PathBuf,
    daemon: Child,
}

impl Bus {
    pub fn new() -> Option<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "specbar-bus-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).unwrap();
        let config = format!(
            "<busconfig><type>session</type><listen>unix:path={}/bus</listen>\
             <auth>EXTERNAL</auth><policy context=\"default\"><allow send_destination=\"*\"/>\
             <allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>",
            dir.display()
        );
        std::fs::write(dir.join("bus.conf"), config).unwrap();
        match Self::daemon(&dir) {
            Some(daemon) => Some(Self { dir, daemon }),
            None => {
                // Not a print: those of a passing test are not shown.
                let _ = writeln!(
                    std::io::stderr(),
                    "SKIPPED: no dbus-daemon, nothing is tested against a bus"
                );
                let _ = std::fs::remove_dir_all(dir);
                None
            }
        }
    }

    fn daemon(dir: &std::path::Path) -> Option<Child> {
        let _ = std::fs::remove_file(dir.join("bus"));
        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}/bus.conf", dir.display()))
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut line = String::new();
        BufReader::new(daemon.stdout.take()?)
            .read_line(&mut line)
            .ok()?;
        assert!(line.starts_with("unix:"), "dbus-daemon did not start");
        Some(daemon)
    }

    pub fn address(&self) -> String {
        format!("unix:path={}/bus", self.dir.display())
    }

    pub fn stop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }

    pub fn start(&mut self) {
        self.daemon = Self::daemon(&self.dir).unwrap();
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        self.stop();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
