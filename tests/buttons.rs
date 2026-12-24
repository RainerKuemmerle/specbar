//! A running bar with buttons of its own: the mouse on them, in a box and in the launcher.

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::Fake;
use common::session::{LEFT, MIDDLE, Popups, RIGHT, Session};

/// The words of the file, once it has `count` of them.
fn words(file: &Path, count: usize) -> Vec<String> {
    let read = || -> Vec<String> {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        text.split_whitespace().map(str::to_owned).collect()
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while read().len() < count {
        assert!(Instant::now() < deadline, "only {:?}", read());
        std::thread::sleep(Duration::from_millis(5));
    }
    read()
}

#[test]
fn clicks_and_the_wheel_run_the_commands_of_the_button_under_the_pointer() {
    let mut fake = Fake::new();
    fake.set_env("PATH", "/usr/bin:/bin");
    let log = fake.file("commands");
    let echo = |word: &str| format!("'echo {word} >> {}'", log.display());
    // Without an icon theme: the pointer needs no pictures.
    let config = format!(
        "[panel]\nitems = [\"launcher\", \"button:two,one\"]\n[launcher]\napps = [\"button:one\"]\n\
         [button.one]\nglyph = \"1\"\ncommand = {}\n\
         [button.two]\nicon = \"nothing\"\ncommand = {}\nmiddle_command = {}\nright_command = {}\n\
         scroll_up_command = {}\nscroll_down_command = {}\n",
        echo("one"),
        echo("two"),
        echo("middle"),
        echo("right"),
        echo("up"),
        echo("down"),
    );
    let popups = Popups {
        config: &config,
        version: None,
    };
    let mut session = Session::start_all(false, false, None, fake, popups);
    session.drain();
    // Cells of 24 px inside 1 px of border and 5 of padding; boxes 2 apart. The launcher's
    // button, then the box's two.
    let (launcher, two, one) = (18, 56, 81);
    let click = |session: &mut Session, y: u32, button: u32| {
        session.over_y(y);
        session.button(button, true);
        session.button(button, false);
    };
    let mut expected = Vec::new();
    for (y, button, word) in [
        (launcher, LEFT, "one"),
        (two, LEFT, "two"),
        (two, MIDDLE, "middle"),
        (two, RIGHT, "right"),
        (one, LEFT, "one"),
    ] {
        click(&mut session, y, button);
        expected.push(word);
        // One at a time: each runs on its own, so that their order is not given.
        assert_eq!(words(&log, expected.len()), expected);
    }
    // No command for these: nothing runs.
    click(&mut session, one, MIDDLE);
    click(&mut session, launcher, RIGHT);
    for (notches, word) in [(-2i32, "up"), (1, "down")] {
        session.over_y(two);
        session.pointer(9, &[0, (120 * notches) as u32]);
        session.pointer(4, &[0, 0, (15 * notches * 256) as u32]);
        session.frame();
        expected.extend(std::iter::repeat_n(word, notches.unsigned_abs() as usize));
        assert_eq!(words(&log, expected.len()), expected);
    }
    session.drain();
    assert_eq!(words(&log, expected.len()), expected);
    session.end();
}
