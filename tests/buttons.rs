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

/// The cells are as large as the `size` of the monitor's section makes them, also after a reload.
#[test]
fn cells_follow_the_size_of_their_monitor_also_after_a_reload() {
    let mut fake = Fake::new();
    fake.set_env("PATH", "/usr/bin:/bin");
    let log = fake.file("commands");
    let button = |name: &str| {
        format!(
            "[button.{name}]\nglyph = \"{name}\"\ncommand = 'echo {name} >> {}'\n",
            log.display()
        )
    };
    let config = |size: u32| {
        format!(
            "[panel]\nitems = [\"button:a,b\"]\n{}{}[[monitor]]\nname = \"TEST-1\"\nsize = {size}\n",
            button("a"),
            button("b")
        )
    };
    let popups = Popups {
        config: &config(84),
        version: None,
    };
    let mut session = Session::start_all(false, false, None, fake, popups);
    // The compositor gives the bar the thickness that it asked for.
    let configure = |session: &mut Session, size: u32| {
        let layer = session.layer_surface;
        common::event(&mut session.peer, layer, 0, &[size, size, 800]);
        session.drain();
    };
    configure(&mut session, 84);
    // At 84 the first cell is 11 to 59 along the bar; at 42 it is 6 to 30, and the second follows.
    let click = |session: &mut Session| {
        session.over_y(45);
        session.button(LEFT, true);
        session.button(LEFT, false);
    };
    click(&mut session);
    assert_eq!(words(&log, 1), ["a"]);
    session.drain();
    session.save(&config(42));
    std::thread::sleep(Duration::from_millis(500));
    configure(&mut session, 42);
    click(&mut session);
    assert_eq!(words(&log, 2), ["a", "b"]);
    session.end();
}
