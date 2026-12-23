//! A tray item for the headless rig: it can do what real ones do, and misbehave. Calls that
//! arrive are printed. Only for a private session bus.
//!
//! `tray_item TITLE [color=RRGGBB] [icon=NAME] [theme_path=DIR] [attention=NAME] [overlay=NAME]
//! [status=Passive|NeedsAttention] [tooltip=TEXT] [menu[=demo|huge|deep|cycle|hang]] [path] [item_is_menu] [no_activate] [hang]`
//!
//! `path` registers by object path, as Ayatana items do. On standard input: `KEY=VALUE` changes
//! one of the above (and `title=`) and signals it, `menu_changed` changes the menu, `quit` leaves,
//! `crash` aborts.

#[path = "../tests/common/item.rs"]
mod item;

use std::io::BufRead;
use std::time::Duration;

use item::{App, MENU_PATH, PATH, Spec, square};
use zruntime::SharedRuntime;

/// Applies one `key` or `key=value`; returns the signal that says so.
fn set(spec: &mut Spec, argument: &str) -> &'static str {
    let (key, value) = argument.split_once('=').unwrap_or((argument, ""));
    let value = value.replace("\\n", "\n");
    match key {
        "title" => spec.title = value,
        "color" => {
            let rgb = u32::from_str_radix(&value, 16).unwrap_or(0);
            let [_, r, g, b] = rgb.to_be_bytes();
            spec.pixmaps = vec![square(24, [255, r, g, b]), square(48, [255, r, g, b])];
            return "NewIcon";
        }
        "icon" => {
            spec.icon_name = value;
            return "NewIcon";
        }
        "theme_path" => {
            spec.theme_path = value;
            return "NewIconThemePath";
        }
        "attention" => {
            spec.attention_name = value;
            return "NewAttentionIcon";
        }
        "overlay" => {
            spec.overlay_name = value;
            return "NewOverlayIcon";
        }
        "status" => {
            spec.status = value;
            return "NewStatus";
        }
        "tooltip" => {
            let (title, description) = value.split_once('\n').unwrap_or((&value, ""));
            spec.tooltip = (title.to_owned(), description.to_owned());
            return "NewToolTip";
        }
        "item_is_menu" => spec.item_is_menu = true,
        "no_activate" => spec.activate = false,
        "hang" => spec.hang = true,
        "menu" => {
            spec.menu = MENU_PATH.to_owned();
            spec.menu_kind = if value.is_empty() {
                "plain".into()
            } else {
                value
            };
        }
        other => eprintln!("tray_item: what is {other:?}?"),
    }
    "NewTitle"
}

fn main() -> zbus::Result<()> {
    let mut arguments = std::env::args().skip(1);
    let title = arguments.next().expect("a title");
    let mut spec = Spec {
        id: title.clone(),
        title,
        ..Spec::default()
    };
    let mut by_path = false;
    for argument in arguments {
        if argument == "path" {
            by_path = true;
        } else {
            set(&mut spec, &argument);
        }
    }
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").expect("a session bus");
    let path = if by_path {
        "/org/ayatana/NotificationItem/test"
    } else {
        PATH
    };

    zruntime::block_on(async {
        let runtime = SharedRuntime::current().expect("a runtime");
        let app = App::new(&address, path, spec).await?;
        let service = if by_path {
            path.to_owned()
        } else {
            app.unique()
        };
        let mut attempts = 0;
        while let Err(error) = app.register(&service).await {
            attempts += 1;
            if attempts > 50 {
                return Err(error);
            }
            runtime.sleep(Duration::from_millis(100)).await;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });
        loop {
            match receiver.try_recv() {
                Ok(line) => match line.as_str() {
                    "quit" => return Ok(()),
                    "crash" => std::process::abort(),
                    "menu_changed" => app.menu_changed().await?,
                    change => {
                        let mut signal = "";
                        app.change(|spec| signal = set(spec, change));
                        app.signal(signal).await?;
                    }
                },
                // Also with standard input closed: it stays until killed.
                Err(_) => runtime.sleep(Duration::from_millis(100)).await,
            }
        }
    })
}
