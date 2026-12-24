//! A made-up UPower for the headless rig, on the bus that `DBUS_SYSTEM_BUS_ADDRESS` names, which
//! must be a private one. It takes its commands on standard input (see `tests/common/upower.rs`);
//! `quit` leaves.

#[path = "../tests/common/upower.rs"]
mod upower;

use std::future::{Future, poll_fn};
use std::io::BufRead;
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use upower::UPower;
use zruntime::SharedRuntime;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address = std::env::var("DBUS_SYSTEM_BUS_ADDRESS")?;
    if address.contains("/var/run/dbus/") || address.contains("/run/dbus/") {
        return Err("not on the system's own bus".into());
    }
    let (sender, lines) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    zruntime::block_on(async {
        let upower = UPower::new(&address).await?;
        upower.appear().await?;
        let runtime = SharedRuntime::current()?;
        let mut serve = pin!(upower.serve());
        let mut commands = pin!(async {
            loop {
                match lines.try_recv() {
                    Ok(line) if line == "quit" => return Ok(()),
                    Ok(line) => upower.command(&line).await?,
                    // Standard input has ended: stay as it is until killed.
                    Err(_) => runtime.sleep(Duration::from_millis(20)).await,
                }
            }
        });
        poll_fn(|cx| {
            if let Poll::Ready(result) = commands.as_mut().poll(cx) {
                return Poll::Ready(result);
            }
            let _ = serve.as_mut().poll(cx);
            Poll::Pending
        })
        .await
    })
}
