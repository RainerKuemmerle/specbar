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

#[test]
fn the_tint2_example_loads_and_is_what_it_says() {
    use specbar::config::{Item, LeftClick};
    let text = include_str!("../examples/tint2.toml");
    let config = Config::parse(text).unwrap();
    // No path of anybody's home.
    assert!(!text.contains("/home/"));
    assert_eq!(
        config.panel.items,
        [
            Item::Launcher,
            Item::Taskbar,
            Item::Buttons(0),
            Item::Tray,
            Item::Battery,
            Item::Volume,
            Item::Clock,
        ]
    );
    assert_eq!(config.launcher.apps[0], "button:start");
    assert_eq!(config.launcher.apps.len(), 4);
    let run = |name: &str| match &config.buttons[name].left {
        LeftClick::Run(command) => command.as_str(),
        LeftClick::Apps => panic!("{name} opens the menu"),
    };
    assert_eq!(run("start"), "fuzzel");
    assert_eq!(run("screenshot"), "grim \"$HOME/screenshot.png\"");
    assert!(config.volume.percentage);
    assert!(config.calendar.grid);
    // Colours, backgrounds and sizes are tint2's, which the defaults have.
    let defaults = Config::default();
    assert_eq!(config.panel.size, defaults.panel.size);
    assert_eq!(config.taskbar, defaults.taskbar);
    assert_eq!(config.tray, defaults.tray);
}

#[test]
fn a_scripts_stale_class_is_dimmed_unless_named() {
    let config = Config::parse("[script.a]\nexec = \"c\"").unwrap();
    let script = &config.scripts["a"];
    assert_eq!(script.states["stale"], script.failed_color);
    let text = "[script.a]\nexec = \"c\"\nstates = { stale = \"#ff0000\" }";
    let script = &Config::parse(text).unwrap().scripts["a"];
    assert_ne!(script.states["stale"], script.failed_color);
}

#[test]
fn media_is_off_by_default_and_has_its_table() {
    use specbar::config::Item;
    let default = Config::default();
    assert!(!default.shows(Item::Media));
    assert_eq!(default.media.max_length, 30);
    assert!(default.media.exclude.is_empty());
    let text = "[panel]\nitems = [\"media\"]\n[media]\nexclude = [\"firefox\"]\n\
                playing_icon = \">\"\nmax_length = 5\npaused_color = \"accent\"";
    let config = Config::parse(text).unwrap();
    assert!(config.shows(Item::Media));
    assert_eq!(config.media.exclude, ["firefox"]);
    assert_eq!(config.media.playing_icon, ">");
    assert_eq!(config.media.max_length, 5);
    assert_ne!(config.media.paused_color, default.media.paused_color);
    for wrong in ["max_length = 0", "exclude = \"vlc\"", "unknown = 1"] {
        assert!(
            Config::parse(&format!("[media]\n{wrong}")).is_err(),
            "{wrong}"
        );
    }
}

/// Nothing in the example pins a size that should follow `panel.size`.
#[test]
fn the_example_follows_another_size() {
    let example = include_str!("../examples/config.toml");
    for size in [24, 72] {
        let thick = example.replacen("\nsize = 42 ", &format!("\nsize = {size} "), 1);
        assert_ne!(thick, example);
        let expected = Config::parse(&format!("[panel]\nsize = {size}")).unwrap();
        assert_eq!(Config::parse(&thick).unwrap(), expected, "{size}");
    }
}

#[test]
fn the_icons_example_loads_and_replaces_every_glyph() {
    let text = include_str!("../examples/icons.toml");
    let config = Config::parse(text).unwrap();
    assert!(!text.contains("/home/"));
    let default = Config::default();
    let (battery, was) = (&config.battery, &default.battery);
    assert!(battery.icons != was.icons && !battery.icons.is_empty());
    assert!(battery.charging_icon != was.charging_icon);
    assert!(battery.plugged_icon != was.plugged_icon);
    let (volume, was) = (&config.volume, &default.volume);
    assert!(volume.icons != was.icons);
    assert!(volume.muted_icon != was.muted_icon);
    assert!(volume.bluetooth_icon != was.bluetooth_icon);
    let (microphone, was) = (&config.microphone_in_use, &default.microphone_in_use);
    assert!(microphone.icon != was.icon && microphone.muted_icon != was.muted_icon);
    assert!(config.brightness.icons != default.brightness.icons);
    let (awake, was) = (&config.keep_awake, &default.keep_awake);
    assert!(awake.icon != was.icon && awake.active_icon != was.active_icon);
    let (media, was) = (&config.media, &default.media);
    assert!(media.playing_icon != was.playing_icon && media.paused_icon != was.paused_icon);
    assert_eq!(config.buttons.len(), 3);
    assert!(text.contains("[script.kernel]") && text.contains("\nglyph = \"\\uF17C\""));
}
