//! An idle bar is one thread that is never woken.

mod common;

use std::time::Duration;

use common::{Fake, threads_and_sleeps};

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
