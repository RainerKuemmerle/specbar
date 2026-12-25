//! SVG files that programs name are drawn by a process of its own, which hostile ones cannot get
//! the bar to wait for or crash with.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use specbar::icons::helper::Helper;

fn helper() -> Helper {
    Helper::new(PathBuf::from(env!("CARGO_BIN_EXE_specbar")))
}

fn svg(body: &str) -> Vec<u8> {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48">{body}</svg>"#)
        .into_bytes()
}

/// 40 levels, each of which draws the one below twice.
fn doubling(element: &str, attribute: &str) -> Vec<u8> {
    let shape = r#"<rect width="48" height="48" fill="white""#;
    let mut body = format!(r#"<{element} id="a0">{shape}/></{element}>"#);
    for level in 1..40 {
        let below = format!(r##"{attribute}="url(#a{})""##, level - 1);
        body += &format!(r#"<{element} id="a{level}" {below}>{shape} {below}/></{element}>"#);
    }
    svg(&format!(r##"{body}{shape} {attribute}="url(#a39)"/>"##))
}

#[test]
fn an_icon_is_drawn() {
    let image = svg(r##"<rect width="24" height="48" fill="#ff0000"/>"##);
    let rgba = helper().render(&image, 48, false).unwrap();
    assert_eq!(rgba.len(), 48 * 48 * 4);
    assert_eq!(rgba[..4], [255, 0, 0, 255]);
    assert_eq!(rgba[47 * 4..48 * 4], [0; 4]);
    // The class of a symbolic icon is marked, to be coloured by the bar.
    let image = svg(r##"<rect class="error" width="48" height="48" fill="#123456"/>"##);
    let rgba = helper().render(&image, 4, true).unwrap();
    assert_eq!(rgba[..4], [0, 255, 0, 255]);
}

#[test]
fn what_cannot_be_drawn_is_an_error() {
    let mut helper = helper();
    assert!(helper.render(b"nonsense", 24, false).is_err());
    // A tile of 40000 pixels a side: 6 GB.
    let huge = svg(concat!(
        r#"<pattern id="p" width="40000" height="40000" patternUnits="userSpaceOnUse">"#,
        r#"<rect width="99999" height="99999"/></pattern>"#,
        r##"<rect width="48" height="48" fill="url(#p)"/>"##
    ));
    assert!(helper.render(&huge, 48, false).is_err());
    let mut missing = Helper::new(PathBuf::from("/nonexistent"));
    assert!(missing.render(&svg("<g/>"), 24, false).is_err());
}

#[test]
fn an_endless_icon_is_given_up_and_soon_no_more_are_tried() {
    let mut helper = helper();
    let begin = Instant::now();
    let endless = [
        doubling("mask", "mask"),
        doubling("clipPath", "clip-path"),
        doubling("mask", "mask"),
        doubling("clipPath", "clip-path"),
        doubling("mask", "mask"),
    ];
    let mut refused = false;
    for image in endless.iter().cycle().take(20) {
        let since = Instant::now();
        let error = helper.render(image, 48, false).unwrap_err();
        if error.contains("others") {
            refused = true;
            break;
        }
        assert!(error.contains("too long"), "{error}");
        assert!(since.elapsed() < Duration::from_secs(10));
    }
    assert!(refused, "still trying after {:?}", begin.elapsed());
    assert!(helper.render(&svg("<g/>"), 24, false).is_err());
    // None is left behind.
    let children = std::fs::read_to_string("/proc/thread-self/children").unwrap_or_default();
    assert_eq!(children.trim(), "");
}
