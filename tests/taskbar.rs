//! The taskbar against a compositor played by hand: what the bar asks of windows, windows that
//! vanish midway, odd event orders and the end of the window list.

mod common;

use std::io::Write;

use common::event;
use common::session::*;

#[test]
fn clicks_and_the_wheel_act_on_the_task_under_the_pointer() {
    let mut s = Session::start(true);
    let a = s.open("a", &[ACTIVATED]);
    let b = s.open("b", &[]);
    let c = s.open("c", &[MINIMIZED]);
    let d = s.open("d", &[MAXIMIZED]);

    // left: minimize the active one, after saying where its task is
    assert_eq!(s.click(0, LEFT), [(a, SET_RECTANGLE), (a, SET_MINIMIZED)]);
    assert_eq!(s.click(1, LEFT), [(b, ACTIVATE)]);
    assert_eq!(s.click(2, LEFT), [(c, UNSET_MINIMIZED), (c, ACTIVATE)]);
    assert_eq!(s.click(1, MIDDLE), [(b, CLOSE)]);
    assert_eq!(s.click(1, RIGHT), [(b, SET_MAXIMIZED)]);
    assert_eq!(s.click(3, RIGHT), [(d, UNSET_MAXIMIZED)]);

    // up shows and focuses, down minimizes, once per notch
    assert_eq!(s.wheel(1, -1), [(b, ACTIVATE)]);
    assert_eq!(s.wheel(1, 1), [(b, SET_RECTANGLE), (b, SET_MINIMIZED)]);
    // nothing for what already holds
    assert_eq!(s.wheel(0, -1), []);
    assert_eq!(s.wheel(2, 1), []);
    // below the tasks
    assert_eq!(s.click(5, LEFT), []);
    s.end();
}

#[test]
fn a_touchpad_needs_a_notch_of_travel() {
    let mut s = Session::start(true);
    let a = s.open("a", &[]);
    s.drain();
    s.over(0);
    let travel = |s: &mut Session, distance: i32| {
        s.pointer(4, &[0, 0, (distance * 256) as u32]);
        s.frame();
        s.asked()
    };
    assert_eq!(travel(&mut s, -7), []);
    assert_eq!(travel(&mut s, -7), []);
    assert_eq!(travel(&mut s, -7), [(a, ACTIVATE)]);
    s.end();
}

#[test]
fn a_window_that_vanishes_is_not_replaced_under_a_held_button() {
    let mut s = Session::start(true);
    let a = s.open("a", &[]);
    let b = s.open("b", &[]);
    s.drain();
    s.over(0);
    s.button(MIDDLE, true);
    // b slides into its place
    event(&mut s.peer, a, 6, &[]);
    assert_eq!(s.asked(), [(a, DESTROY)]);
    s.button(MIDDLE, false);
    assert_eq!(s.asked(), []);
    // and takes the next click, with no motion of the pointer
    s.button(MIDDLE, true);
    s.button(MIDDLE, false);
    assert_eq!(s.asked(), [(b, CLOSE)]);
    s.end();
}

#[test]
fn only_visible_changes_redraw() {
    let mut s = Session::start(true);
    let a = s.open("a", &[]);
    assert!(s.commits() > 0);
    for title in ["one", "two", "three"] {
        s.text(a, 0, title.as_bytes());
        s.done(a);
    }
    assert_eq!(s.commits(), 0, "a title");
    s.state(a, &[]);
    s.done(a);
    assert_eq!(s.commits(), 0, "the same state");
    s.state(a, &[ACTIVATED]);
    assert_eq!(s.commits(), 0, "before done");
    s.done(a);
    assert_eq!(s.commits(), 1);
    s.end();
}

#[test]
fn odd_orders_and_odd_data_are_survived() {
    let mut s = Session::start(true);
    // closed before its first done
    event(&mut s.peer, s.manager, 0, &[SERVER]);
    event(&mut s.peer, SERVER, 6, &[]);
    s.handles = 1;
    // events after closed
    s.text(SERVER, 0, b"late");
    s.done(SERVER);
    let a = s.open("a", &[]);
    // done twice, parents that are itself, gone or each other, strings that are not UTF-8
    s.done(a);
    event(&mut s.peer, a, 7, &[a]);
    s.done(a);
    event(&mut s.peer, a, 7, &[SERVER]);
    s.text(a, 0, &[0xff, 0xfe]);
    s.text(a, 1, &"long".repeat(500).into_bytes());
    s.state(a, &[7, 99, u32::MAX]);
    s.done(a);
    let b = s.open("b", &[]);
    event(&mut s.peer, a, 7, &[b]);
    s.done(a);
    event(&mut s.peer, b, 7, &[a]);
    s.done(b);
    // a loop of parents hides neither; b sorts before the long id
    assert_eq!(s.click(0, MIDDLE), [(b, CLOSE)]);
    assert_eq!(s.click(1, MIDDLE), [(a, CLOSE)]);
    // closed between press and release, with events still on the way
    s.over(0);
    s.button(LEFT, true);
    event(&mut s.peer, b, 6, &[]);
    s.button(LEFT, false);
    s.state(b, &[ACTIVATED]);
    s.done(b);
    assert_eq!(s.asked(), [(b, DESTROY)]);
    s.end();
}

#[test]
fn more_windows_than_are_listed() {
    let mut s = Session::start(true);
    let mut wire = Vec::new();
    for n in 0..300 {
        let handle = SERVER + n;
        for (object, opcode, argument) in [(s.manager, 0, Some(handle)), (handle, 5, None)] {
            let size = 8 + 4 * u32::from(argument.is_some());
            let header = [object, size << 16 | opcode];
            wire.extend(
                header
                    .into_iter()
                    .chain(argument)
                    .flat_map(u32::to_ne_bytes),
            );
        }
    }
    let mut writer = s.peer.try_clone().unwrap();
    let writing = std::thread::spawn(move || writer.write_all(&wire).unwrap());
    // Before draining, which writes to the same socket.
    writing.join().unwrap();
    let destroyed = s
        .drain()
        .iter()
        .filter(|r| r.1 == DESTROY && r.0 >= SERVER)
        .count();
    assert_eq!(destroyed, 300 - 256);
    s.end();
}

#[test]
fn the_end_of_the_list_empties_the_taskbar() {
    let mut s = Session::start(true);
    let a = s.open("a", &[]);
    s.drain();
    event(&mut s.peer, s.manager, 1, &[]);
    let seen = s.drain();
    assert!(seen.iter().any(|r| (r.0, r.1) == (a, DESTROY)));
    assert!(
        seen.iter().any(|r| (r.0, r.1) == (s.surface, 6)),
        "not redrawn"
    );
    assert_eq!(s.click(0, LEFT), []);
    s.end();
}

#[test]
fn without_the_window_protocol_the_bar_runs_with_an_empty_taskbar() {
    let mut s = Session::start(false);
    assert_eq!(s.click(0, LEFT), []);
    assert_eq!(s.wheel(0, 1), []);
    s.end();
}
