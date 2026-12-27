//! `--info`, `--version` and `--help`: they answer and end, and start no bar.

mod common;

use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::process::{Command, Stdio};
use std::thread;

use common::Fake;

#[test]
fn version_and_help_need_nothing() {
    let version = format!("specbar {}\n", env!("CARGO_PKG_VERSION"));
    for option in ["--version", "-V"] {
        let outcome = Fake::new().specbar(&[option]).exit();
        assert_eq!(outcome, (Some(0), version.clone()));
    }
    for option in ["--help", "-h"] {
        let (status, output) = Fake::new().specbar(&[option]).exit();
        assert_eq!(status, Some(0));
        for named in ["--config", "--info", "--version", "--help"] {
            assert!(output.contains(named), "{output}");
        }
    }
}

#[test]
fn a_reader_that_goes_away_is_no_crash() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_specbar"))
        .arg("--help")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let mut said = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    assert!(!said.contains("panicked"), "{said}");
    assert!(child.wait().unwrap().success());
}

#[test]
fn without_a_session_it_says_what_is_not_there() {
    let mut fake = Fake::new();
    let home = fake.socket().parent().unwrap().to_owned();
    fake.set_env("HOME", home.to_str().unwrap());
    let script = home.join("bin/translations");
    std::fs::create_dir_all(&script).unwrap();
    let file = fake.file("c.toml");
    let config = "language = 'de'\n[script.a]\nexec = '~/bin/a.sh'\n[script.b]\nexec = 'date'\n";
    std::fs::write(&file, config).unwrap();
    let (status, output) = fake
        .specbar(&["--info", "-c", file.to_str().unwrap()])
        .exit();
    assert_eq!(status, Some(0), "{output}");
    for line in [
        // Nothing lists the two scripts.
        "configuration: ~/c.toml, good, 2 warnings",
        "language: de",
        "translations of script:a: ~/bin/translations",
        "translations of script:b: none, no script file is seen in exec",
        "labwc IPC (window list, keyboard layouts): LABWC_IPC_SOCK not set",
        "session bus (tray, media): no address",
    ] {
        assert!(output.lines().any(|l| l == line), "{line}\n{output}");
    }
    assert!(output.contains("cannot connect"), "{output}");
    assert!(output.contains("no-system-bus, No such file"), "{output}");
    assert!(!output.contains(home.to_str().unwrap()), "{output}");
}

#[test]
fn a_bad_configuration_is_named_and_the_rest_still_told() {
    let fake = Fake::new();
    let file = fake.file("c.toml");
    std::fs::write(&file, "[panel]\ncolour = 1\n").unwrap();
    let (status, output) = fake
        .specbar(&["-c", file.to_str().unwrap(), "--info"])
        .exit();
    assert_eq!(status, Some(1), "{output}");
    assert!(
        output.contains("configuration: bad, 1 mistake\n"),
        "{output}"
    );
    assert!(output.contains("c.toml:2:1: error: "), "{output}");
    assert!(output.contains("compositor: "), "{output}");
}

/// The event `wl_registry.global` of the registry with the id 2.
fn global(name: u32, interface: &str, version: u32) -> Vec<u8> {
    let mut text = interface.as_bytes().to_vec();
    text.push(0);
    let length = u32::try_from(text.len()).unwrap();
    text.resize(text.len().next_multiple_of(4), 0);
    let size = 8 + 4 + 4 + u32::try_from(text.len()).unwrap() + 4;
    let mut event = Vec::new();
    for word in [2, size << 16, name, length] {
        event.extend(word.to_ne_bytes());
    }
    event.extend(text);
    event.extend(version.to_ne_bytes());
    event
}

#[test]
fn what_the_compositor_offers_and_lacks() {
    let fake = Fake::new();
    let listener = UnixListener::bind(fake.socket()).unwrap();
    let bar = fake.specbar(&["--info"]);
    let server = thread::spawn(move || {
        let (mut peer, _) = listener.accept().unwrap();
        // get_registry and sync.
        peer.read_exact(&mut [0; 24]).unwrap();
        for (name, interface) in ["wl_output", "zwlr_layer_shell_v1", "wl_output"]
            .iter()
            .enumerate()
        {
            let event = global(u32::try_from(name).unwrap(), interface, 4);
            peer.write_all(&event).unwrap();
        }
        // wl_callback.done of the callback with the id 3.
        for word in [3u32, 12 << 16, 0] {
            peer.write_all(&word.to_ne_bytes()).unwrap();
        }
        // It asks for nothing more.
        let mut rest = Vec::new();
        peer.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty(), "{rest:?}");
    });
    let (status, output) = bar.exit();
    assert_eq!(status, Some(0), "{output}");
    assert!(output.contains(", connected, 2 outputs\n"), "{output}");
    assert!(
        output.contains("  zwlr_layer_shell_v1: version 4\n"),
        "{output}"
    );
    assert!(
        output.contains("  ext_workspace_manager_v1: missing: no workspaces\n"),
        "{output}"
    );
    server.join().unwrap();
}

#[test]
fn a_compositor_that_hangs_is_told_and_not_waited_for() {
    let fake = Fake::new();
    let _listener = UnixListener::bind(fake.socket()).unwrap();
    let mut bar = fake.specbar(&["--info"]);
    let mut output = String::new();
    bar.0
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut output)
        .unwrap();
    assert!(output.contains("no answer within 3 s"), "{output}");
    assert!(output.contains("sound server"), "{output}");
}
