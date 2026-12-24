//! An idle bar is one thread that is never woken.

mod common;

use std::time::Duration;

use common::Fake;

/// Threads of the process and how often they have gone to sleep, which is once per wakeup.
fn threads_and_sleeps(pid: u32) -> (usize, u64) {
    let mut threads = 0;
    let mut sleeps = 0;
    for task in std::fs::read_dir(format!("/proc/{pid}/task")).unwrap() {
        let status = std::fs::read_to_string(task.unwrap().path().join("status")).unwrap();
        let count = status
            .lines()
            .find_map(|line| line.strip_prefix("voluntary_ctxt_switches:"))
            .unwrap();
        threads += 1;
        sleeps += count.trim().parse::<u64>().unwrap();
    }
    (threads, sleeps)
}

#[test]
fn an_idle_bar_does_not_wake_up() {
    let fake = Fake::new();
    let (bar, _peer) = fake.connected();
    std::thread::sleep(Duration::from_millis(300));
    // The supervisor that was started, and the bar.
    let both = [bar.0.id(), bar.pid()].map(threads_and_sleeps);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!([bar.0.id(), bar.pid()].map(threads_and_sleeps), both);
    assert_eq!(both.map(|b| b.0), [1, 1], "threads");
}
