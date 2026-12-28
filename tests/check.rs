//! `specbar --check` run as a program: what it says of the files in `tests/data/mistakes`, its
//! statuses and its colours. Write the expected output again with
//! `CHECK_WRITE=1 cargo test --test check`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/mistakes")
}

/// The program with nothing of this session: no compositor, no bus, no home.
fn specbar(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_specbar"));
    command
        .args(args)
        .current_dir(data())
        .env_clear()
        .env("HOME", "/nonexistent")
        .env("XDG_DATA_HOME", "/nonexistent")
        .env("XDG_DATA_DIRS", "/nonexistent");
    command
}

fn run(args: &[&str]) -> (i32, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = specbar(args).output().unwrap();
    (
        status.code().unwrap(),
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

#[test]
fn every_file_is_told_of_as_written_down() {
    let mut files: Vec<String> = fs::read_dir(data())
        .unwrap()
        .filter_map(|entry| entry.unwrap().file_name().into_string().ok())
        .filter(|name| name.ends_with(".toml"))
        .collect();
    files.sort();
    assert!(files.len() >= 11, "{files:?}");
    for name in files {
        let (status, out, err) = run(&["--check", "-c", &name]);
        let said = format!("{out}{err}");
        let expected = data().join(name.replace(".toml", ".txt"));
        if std::env::var_os("CHECK_WRITE").is_some() {
            fs::write(&expected, &said).unwrap();
        }
        assert_eq!(said, fs::read_to_string(&expected).unwrap(), "{name}");
        let good = name.ends_with("warnings.toml");
        assert_eq!(status, i32::from(!good), "{name}");
        // What is fine is said on standard output, a mistake on standard error.
        assert_eq!(out.is_empty(), !good, "{name}: {out}{err}");
        assert!(
            !said.chars().any(|c| c.is_control() && c != '\n'),
            "{name}: control characters"
        );
    }
}

#[test]
fn the_statuses_and_the_options() {
    let (status, out, _) = run(&["--check", "-c", "../../../examples/config.toml"]);
    assert_eq!(status, 0, "{out}");
    assert!(out.contains("no mistakes"), "{out}");
    let strict = ["--check", "--warnings-status", "-c"];
    for (file, expected) in [
        ("warnings.toml", 3),
        ("form.toml", 1),
        ("../../../examples/config.toml", 0),
    ] {
        let (status, ..) = run(&[strict[0], strict[1], strict[2], file]);
        assert_eq!(status, expected, "{file}");
    }
    // Without any file the defaults apply, which are fine.
    assert_eq!(run(&["--check"]).0, 0);
    for args in [
        &["--warnings-status"][..],
        &["--check", "--info"],
        &["--check", "-c"],
        &["--check", "--nothing"],
    ] {
        assert_eq!(run(args).0, 2, "{args:?}");
    }
}

#[test]
fn a_file_that_cannot_be_read() {
    let dir = std::env::temp_dir().join(format!("specbar-check-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, bytes: &[u8]| {
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        path.to_str().unwrap().to_owned()
    };
    let not_utf8 = write("latin.toml", b"[panel]\nicon_theme = \"\xe9\"\n");
    let large = write("large.toml", &vec![b'\n'; 2 << 20]);
    let missing = dir.join("missing.toml").to_str().unwrap().to_owned();
    let directory = dir.to_str().unwrap().to_owned();
    for (file, expected) in [
        (&not_utf8, "latin.toml:2:15: error: not UTF-8"),
        (&large, "larger than"),
        (&missing, "No such file"),
        (&directory, "error: "),
    ] {
        let (status, out, err) = run(&["--check", "-c", file]);
        assert_eq!((status, out.as_str()), (1, ""), "{file}: {err}");
        assert!(err.contains(expected), "{file}: {err}");
    }
    fs::remove_dir_all(&dir).unwrap();
}

/// What is said with the colours of a terminal, and without.
fn coloured(text: &str) -> bool {
    text.contains('\x1b')
}

#[test]
fn colours_only_on_a_terminal() {
    // A pipe.
    assert!(!coloured(&run(&["--check", "-c", "form.toml"]).2));

    for (environment, expected) in [
        (&[("TERM", "xterm")][..], true),
        (&[("TERM", "xterm"), ("NO_COLOR", "")], true),
        (&[("TERM", "xterm"), ("NO_COLOR", "1")], false),
        (&[("TERM", "dumb")], false),
    ] {
        let said = on_a_terminal(environment);
        assert!(said.contains("unknown key"), "{said}");
        assert_eq!(coloured(&said), expected, "{environment:?}: {said}");
    }
}

/// Standard error of a check of `form.toml` when it is a terminal.
fn on_a_terminal(environment: &[(&str, &str)]) -> String {
    use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
    use std::io::Read;

    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    grantpt(&master).unwrap();
    unlockpt(&master).unwrap();
    let name = ptsname(&master, Vec::new()).unwrap();
    let terminal = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(name.to_str().unwrap())
        .unwrap();
    let mut command = specbar(&["--check", "-c", "form.toml"]);
    command
        .envs(environment.iter().copied())
        .stdout(std::process::Stdio::null())
        .stderr(terminal);
    let mut child = command.spawn().unwrap();
    // Its end of the terminal, so that reading ends with the program.
    drop(command);
    let mut said = Vec::new();
    let mut master = fs::File::from(master);
    let mut piece = [0; 4096];
    while let Ok(length @ 1..) = master.read(&mut piece) {
        said.extend_from_slice(&piece[..length]);
    }
    child.wait().unwrap();
    String::from_utf8(said).unwrap().replace('\r', "")
}

/// Broken files of many kinds: no panic, no hang and a bounded answer.
#[test]
fn broken_files_are_answered() {
    let dir = std::env::temp_dir().join(format!("specbar-broken-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("c.toml");
    let example = fs::read(data().join("../../../examples/config.toml")).unwrap();
    let mut cases: Vec<Vec<u8>> = Vec::new();
    // Cut off, and with bytes changed.
    for at in (0..example.len()).step_by(example.len() / 60) {
        cases.push(example[..at].to_vec());
        for byte in [b'"', b'[', b'=', b'x', b'9', 0, 0xff] {
            let mut changed = example.clone();
            changed[at] = byte;
            cases.push(changed);
        }
    }
    // Without its comments, every key of it given a wrong value.
    let text = String::from_utf8(example).unwrap();
    for wrong in ["-1", "\"x\"", "[]", "{}", "99999999999999999999", "1e999"] {
        let all: String = text
            .lines()
            .map(|line| match line.split_once(" = ") {
                Some((key, _)) if !line.starts_with('#') => format!("{key} = {wrong}\n"),
                _ => format!("{line}\n"),
            })
            .collect();
        cases.push(all.into_bytes());
    }
    for deep in ["[", "{a=", "a."] {
        cases.push(format!("x = {}", deep.repeat(100_000)).into_bytes());
    }
    cases.push("[[monitor]]\n".repeat(20_000).into_bytes());
    cases.push("[button.a]\nfoo = 1\n".repeat(2).into_bytes());
    let many = (0..5_000).map(|n| format!("[script.s{n}]\nfoo = 1\n"));
    cases.push(many.collect::<String>().into_bytes());
    let many = (0..30_000).map(|n| format!("k{n} = 1\n"));
    cases.push(many.collect::<String>().into_bytes());
    let long = format!("[panel]\nitems = [{}]\n", "\"x\",".repeat(100_000));
    cases.push(long.into_bytes());
    assert!(cases.len() > 450, "{}", cases.len());

    for (number, case) in cases.iter().enumerate() {
        fs::write(&file, case).unwrap();
        let mut child = specbar(&["--check", "-c", file.to_str().unwrap()])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let started = std::time::Instant::now();
        let limit = std::time::Duration::from_secs(60);
        // The answer is bounded, so it fits the pipes.
        while child.try_wait().unwrap().is_none() {
            assert!(started.elapsed() < limit, "case {number} hangs");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let output = child.wait_with_output().unwrap();
        let status = output.status.code();
        assert!(matches!(status, Some(0 | 1)), "case {number}: {status:?}");
        let length = output.stdout.len() + output.stderr.len();
        assert!(length < 40_000, "case {number}: {length} bytes");
    }
    fs::remove_dir_all(&dir).unwrap();
}

/// Warnings that depend on what is installed: fonts, icon themes and programs' entries.
fn of_this_machine(line: &str) -> bool {
    ["no font of family", "no icon theme", "cannot be used"]
        .iter()
        .any(|part| line.contains(part))
}

/// Warnings must not cry wolf: the examples, the themes and what the guides show give none.
#[test]
fn what_is_shipped_and_shown_gives_no_warning() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("specbar-shown-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut files = Vec::new();
    for name in ["config", "tint2", "icons"] {
        files.push(root.join(format!("examples/{name}.toml")));
    }
    let entries = |of: &str| fs::read_dir(root.join(of)).unwrap().map(|e| e.unwrap());
    let mut texts: Vec<String> = entries("themes")
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|name| Some(format!("theme = \"{}\"\n", name.strip_suffix(".toml")?)))
        .collect();
    let guides = entries("docs").map(|e| e.path());
    for path in guides.chain([root.join("README.md")]) {
        if path.extension().is_some_and(|e| e == "md") {
            let text = fs::read_to_string(path).unwrap();
            for block in text.split("\n```toml\n").skip(1) {
                texts.push(block.split("\n```").next().unwrap().to_owned());
            }
        }
    }
    for (number, text) in texts.iter().enumerate() {
        let path = dir.join(format!("{number}.toml"));
        fs::write(&path, text).unwrap();
        files.push(path);
    }
    assert!(files.len() > 30, "{}", files.len());
    let mut wrong = String::new();
    for file in &files {
        let (status, out, err) = run(&["--check", "-c", file.to_str().unwrap()]);
        let warnings: Vec<&str> = out
            .lines()
            .filter(|line| line.contains(": warning: ") && !of_this_machine(line))
            .collect();
        if status != 0 || !warnings.is_empty() {
            let text = fs::read_to_string(file).unwrap();
            let text = if text.len() < 600 { &text } else { "" };
            wrong += &format!("{}\n{text}\n{warnings:?}\n{err}\n", file.display());
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
    fs::remove_dir_all(&dir).unwrap();
}
