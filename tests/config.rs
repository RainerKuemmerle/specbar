//! The configuration as the binary reports it, and the example file.

mod common;

use common::Fake;
use specbar::Config;

#[test]
fn the_example_is_the_default() {
    let example = include_str!("../examples/config.toml");
    assert_eq!(Config::parse(example).unwrap(), Config::default());
}

#[test]
fn a_bad_file_is_reported_before_connecting() {
    let fake = Fake::new();
    let path = fake.socket().with_file_name("config.toml");
    std::fs::write(&path, "[panel]\nwidth = 42\ncolour = 1\n").unwrap();
    let path = path.to_str().unwrap();
    for option in ["-c", "--config"] {
        // No compositor listens: the file is read first.
        let (status, output) = fake.specbar(&[option, path]).exit();
        assert_eq!(status, Some(1), "{output}");
        assert!(
            output.starts_with(&format!("specbar: {path}: ")),
            "{output}"
        );
        assert!(output.contains("line 3"), "{output}");
        assert!(output.contains("colour"), "{output}");
    }
}

#[test]
fn a_missing_file_and_a_missing_path_are_reported() {
    let (status, output) = Fake::new().specbar(&["-c", "/nonexistent"]).exit();
    assert_eq!(status, Some(1), "{output}");
    assert!(output.starts_with("specbar: /nonexistent: "), "{output}");

    let (status, output) = Fake::new().specbar(&["--config"]).exit();
    assert_eq!(status, Some(2));
    assert_eq!(output, "specbar: --config needs a path\n");
}
