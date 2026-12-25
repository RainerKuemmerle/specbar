//! The runner of `[script.NAME]` on a loop of its own: what the commands say, their failures, and
//! that no process stays behind.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::poll_fn;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::rc::Rc;
use std::task::Poll;
use std::time::{Duration, Instant};

use specbar::script::{Failure, Output, Scripts, Spec};
use specbar::spawn::Children;
use zruntime::SharedRuntime;

/// A directory of one test's own.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("specbar-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.0.join(file)).unwrap_or_default()
    }

    /// The process groups that commands have noted in `groups`, with `echo $$` or `ps`.
    fn groups(&self) -> Vec<i32> {
        self.read("groups")
            .lines()
            .filter_map(|l| l.trim().parse().ok())
            .collect()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The group of the shell that runs a command is that of the guard above it.
const NOTE_GROUP: &str = "cut -d' ' -f5 /proc/$$/stat >>groups;";

/// The processes of `group` that still run.
fn members(group: i32) -> usize {
    std::fs::read_dir("/proc")
        .unwrap()
        .filter_map(|e| std::fs::read_to_string(e.ok()?.path().join("stat")).ok())
        .filter(|stat| {
            let mut fields = stat.rsplit(')').next().unwrap().split_whitespace();
            let state = fields.next();
            let group_of = fields.nth(1).and_then(|g| g.parse().ok());
            group_of == Some(group) && state != Some("Z")
        })
        .count()
}

fn all_gone(groups: &[i32]) {
    assert!(!groups.is_empty(), "no command ran");
    let until = Instant::now() + Duration::from_secs(5);
    while groups.iter().any(|g| members(*g) > 0) {
        assert!(Instant::now() < until, "left behind: {groups:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn spec(dir: &Path, exec: &str, interval: Option<u64>, timeout_ms: u64) -> Spec {
    Spec {
        exec: format!("cd '{}' || exit; {NOTE_GROUP} {exec}", dir.display()),
        interval: interval.map(Duration::from_millis),
        timeout: Duration::from_millis(timeout_ms),
        environment: Default::default(),
    }
}

/// Runs `specs` until `done` says so, and returns how often something changed.
fn run(
    specs: BTreeMap<String, Spec>,
    mut done: impl FnMut(&Scripts, Duration) -> bool,
) -> (usize, Scripts) {
    zruntime::block_on(async {
        let runtime = SharedRuntime::current().unwrap();
        let children = Rc::new(RefCell::new(Children::default()));
        let mut scripts = Scripts::new(&runtime, children);
        scripts.set(specs);
        let started = Instant::now();
        let mut changes = 0;
        let mut tick = pin!(runtime.sleep(Duration::from_millis(10)));
        poll_fn(|cx| {
            loop {
                if scripts.poll(cx).is_ready() {
                    changes += 1;
                    continue;
                }
                if done(&scripts, started.elapsed()) {
                    return Poll::Ready(());
                }
                assert!(started.elapsed() < Duration::from_secs(20), "it never came");
                if tick.as_mut().poll(cx).is_pending() {
                    return Poll::Pending;
                }
                tick.set(runtime.sleep(Duration::from_millis(10)));
            }
        })
        .await;
        (changes, scripts)
    })
}

fn one(spec: Spec) -> BTreeMap<String, Spec> {
    [("s".to_owned(), spec)].into()
}

fn text(scripts: &Scripts) -> Option<&str> {
    scripts.state("s").0.map(|o| o.text.as_str())
}

fn failure(scripts: &Scripts) -> Option<&Failure> {
    scripts.state("s").1
}

#[test]
fn a_run_with_an_interval_is_repeated_and_its_output_read_whole() {
    let dir = Dir::new("interval");
    let exec = "echo x >>runs; printf '%s\\ntip\\nwarning\\n' $(wc -l <runs)";
    let (changes, scripts) = run(one(spec(&dir.0, exec, Some(50), 5000)), |s, _| {
        text(s) == Some("3")
    });
    let output = scripts.state("s").0.unwrap();
    assert_eq!(output.tooltip.as_deref(), Some("tip"));
    assert_eq!(output.classes, ["warning"]);
    assert!(changes >= 3, "{changes}");
    drop(scripts);
    all_gone(&dir.groups());
}

#[test]
fn a_failure_is_told_and_the_last_output_kept() {
    let dir = Dir::new("failure");
    let exec = "if [ -e again ]; then exit 3; fi; touch again; echo good";
    let (_, scripts) = run(one(spec(&dir.0, exec, Some(30), 5000)), |s, _| {
        failure(s).is_some()
    });
    assert_eq!(text(&scripts), Some("good"));
    assert_eq!(failure(&scripts), Some(&Failure::Status(3)));
}

#[test]
fn a_run_that_hangs_is_killed_with_all_it_started() {
    let dir = Dir::new("hang");
    let exec = "sleep 30 & sleep 30";
    let (_, scripts) = run(one(spec(&dir.0, exec, Some(60_000), 300)), |s, _| {
        failure(s).is_some()
    });
    assert!(matches!(failure(&scripts), Some(Failure::Timeout(_))));
    all_gone(&dir.groups());
}

#[test]
fn what_a_run_leaves_in_the_background_goes_with_it() {
    let dir = Dir::new("background");
    let exec = "sleep 30 >/dev/null & echo ok";
    let (_, scripts) = run(one(spec(&dir.0, exec, Some(60_000), 5000)), |s, _| {
        text(s) == Some("ok")
    });
    assert_eq!(failure(&scripts), None);
    all_gone(&dir.groups());
}

#[test]
fn each_line_of_a_lasting_script_updates_and_a_long_one_is_passed_over() {
    let dir = Dir::new("lines");
    let exec = "echo one; sleep 0.3; head -c 100000 /dev/zero | tr '\\0' x; echo; \
                printf '{\"text\":\"tw'; sleep 0.2; printf 'o\"}\\n'; sleep 30";
    let mut seen = Vec::new();
    let (_, scripts) = run(one(spec(&dir.0, exec, None, 0)), |s, _| {
        if let Some(text) = text(s)
            && seen.last().map(String::as_str) != Some(text)
        {
            seen.push(text.to_owned());
        }
        text(s) == Some("two")
    });
    assert_eq!(seen, ["one", "two"]);
    drop(scripts);
    all_gone(&dir.groups());
}

#[test]
fn a_flood_changes_the_bar_a_few_times_a_second() {
    let dir = Dir::new("flood");
    let exec = "n=0; while :; do n=$((n+1)); echo $n; done";
    let (changes, scripts) = run(one(spec(&dir.0, exec, None, 0)), |_, ran| {
        ran > Duration::from_secs(1)
    });
    assert!((2..=14).contains(&changes), "{changes}");
    assert_ne!(scripts.state("s").0, Some(&Output::default()));
    drop(scripts);
    all_gone(&dir.groups());
}

#[test]
fn a_lasting_script_that_ends_is_started_again_more_and_more_slowly() {
    let dir = Dir::new("backoff");
    let exec = "echo x >>runs; echo up; exit 1";
    let (_, scripts) = run(one(spec(&dir.0, exec, None, 0)), |_, ran| {
        ran > Duration::from_millis(3700)
    });
    // At 0, 1 and 3 seconds.
    assert_eq!(dir.read("runs").lines().count(), 3);
    assert_eq!(failure(&scripts), Some(&Failure::Status(1)));
    assert_eq!(text(&scripts), Some("up"));
    drop(scripts);
    all_gone(&dir.groups());
}

#[test]
fn what_is_no_longer_wanted_stops_and_what_stays_keeps_running() {
    zruntime::block_on(async {
        let dir = Dir::new("set");
        let runtime = SharedRuntime::current().unwrap();
        let children = Rc::new(RefCell::new(Children::default()));
        let mut scripts = Scripts::new(&runtime, Rc::clone(&children));
        let lasting = |name: &str| {
            let exec = format!("echo {name} >>runs; sleep 30");
            (name.to_owned(), spec(&dir.0, &exec, None, 0))
        };
        let wait = async || runtime.sleep(Duration::from_millis(300)).await;
        let poll = async |scripts: &mut Scripts| {
            poll_fn(|cx| {
                while scripts.poll(cx).is_ready() {}
                Poll::Ready(())
            })
            .await;
        };
        scripts.set([lasting("a"), lasting("b")].into());
        poll(&mut scripts).await;
        wait().await;
        scripts.set([lasting("a")].into());
        poll(&mut scripts).await;
        wait().await;
        assert_eq!(dir.read("runs").lines().count(), 2);
        let groups = dir.groups();
        assert_eq!(groups.iter().filter(|g| members(**g) > 0).count(), 1);
        scripts.set(BTreeMap::new());
        all_gone(&groups);
        wait().await;
        children.borrow_mut().reap();
        assert_eq!(children.borrow().running(), 0);
    });
}

/// Runs an example script against a made-up `/proc` and `/sys` and reads what it prints.
fn example(name: &str, dir: &Dir) -> Output {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scripts");
    let printed = std::process::Command::new("sh")
        .arg(path.join(name))
        .env("PROC", &dir.0)
        .env("SYS", &dir.0)
        .env_remove("SENSOR")
        .output()
        .unwrap();
    assert!(printed.status.success(), "{name}: {printed:?}");
    Output::of_run(&printed.stdout)
}

#[test]
fn the_memory_and_temperature_examples_print_what_the_bar_reads() {
    let dir = Dir::new("examples");
    let meminfo = "MemTotal: 16777216 kB\nMemFree: 1 kB\nMemAvailable: 2097152 kB\n";
    std::fs::write(dir.0.join("meminfo"), meminfo).unwrap();
    let memory = example("memory.sh", &dir);
    assert_eq!(memory.text, "87%");
    assert_eq!(memory.classes, ["warning"]);
    assert_eq!(memory.tooltip.as_deref(), Some("Memory 14.0 of 16.0 GiB"));

    // No sensor: nothing to show, and no failure.
    assert_eq!(example("temperature.sh", &dir), Output::default());
    for (zone, kind, milli) in [(0, "acpitz", 20_000), (1, "x86_pkg_temp", 91_500)] {
        let zone = dir.0.join(format!("class/thermal/thermal_zone{zone}"));
        std::fs::create_dir_all(&zone).unwrap();
        std::fs::write(zone.join("type"), format!("{kind}\n")).unwrap();
        std::fs::write(zone.join("temp"), format!("{milli}\n")).unwrap();
    }
    let temperature = example("temperature.sh", &dir);
    assert_eq!(temperature.text, "91\u{b0}C");
    assert_eq!(temperature.classes, ["critical"]);
}

#[test]
fn the_processor_example_prints_the_load_between_two_readings() {
    let dir = Dir::new("cpu");
    let stat = dir.0.join("stat");
    std::fs::write(&stat, "cpu  100 0 100 800 0 0 0 0 0 0\n").unwrap();
    // Each pause of the script brings the next reading, in place of the real one.
    let bin = dir.0.join("sleep");
    let next = "#!/bin/sh\necho 'cpu  200 0 150 850 0 0 0 0 0 0' >\"$PROC/stat\"\n";
    std::fs::write(&bin, next).unwrap();
    let executable = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&bin, executable).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scripts/cpu.sh");
    let path = format!("{}:{}", dir.0.display(), std::env::var("PATH").unwrap());
    let mut running = std::process::Command::new("sh")
        .arg(script)
        .env("PROC", &dir.0)
        .env("PATH", path)
        .stdout(std::process::Stdio::piped())
        // It may be killed while it starts the next one.
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    std::io::BufRead::read_line(
        &mut std::io::BufReader::new(running.stdout.take().unwrap()),
        &mut line,
    )
    .unwrap();
    running.kill().unwrap();
    running.wait().unwrap();
    let output = Output::of_line(line.as_bytes());
    // 150 of 200 ticks were busy.
    assert_eq!((output.text.as_str(), output.percentage), ("75%", Some(75)));
    assert_eq!(output.classes, ["warning"]);
}
