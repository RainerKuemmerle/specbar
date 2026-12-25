//! A made-up media player for the headless rig, on the bus that `DBUS_SESSION_BUS_ADDRESS` names,
//! which must be a private one: `fake_player NAME [COMMAND...]`. It takes further commands on
//! standard input (see `tests/common/mpris.rs`), prints what it is asked to do, and `quit` leaves.

#[path = "../tests/common/mpris.rs"]
mod mpris;

use std::future::{Future, poll_fn};
use std::io::BufRead;
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use mpris::Player;
use zruntime::SharedRuntime;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS")?;
    if address.contains("/run/user/") {
        return Err("not on the desktop's own bus".into());
    }
    let mut args = std::env::args().skip(1);
    let name = args.next().ok_or("usage: fake_player NAME [COMMAND...]")?;
    let (sender, lines) = std::sync::mpsc::channel::<String>();
    let first: Vec<String> = args.collect();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    zruntime::block_on(async {
        let player = Player::new(&address, &name).await?;
        for command in &first {
            player.command(command).await?;
        }
        player.appear().await?;
        let runtime = SharedRuntime::current()?;
        let mut serve = pin!(player.serve());
        let mut commands = pin!(async {
            loop {
                for method in player.asked() {
                    println!("{name} asked {method}");
                }
                match lines.try_recv() {
                    Ok(line) if line == "quit" => return Ok(()),
                    Ok(line) => player.command(&line).await?,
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
