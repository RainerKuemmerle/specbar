//! A made-up sound server for the headless rig and the screenshots, on the socket given as the
//! argument. It takes its commands on standard input (see `tests/common/pulse.rs`); `log` prints
//! the changes asked of it, and `quit` leaves.

#[path = "../tests/common/pulse.rs"]
mod pulse;

use std::io::BufRead;
use std::path::PathBuf;

fn main() {
    let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: fake_pulse SOCKET");
        std::process::exit(2);
    };
    let server = pulse::Server::start(&path);
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match line.as_str() {
            "quit" => return,
            "log" => println!("{:?}", server.writes()),
            line => server.command(line),
        }
    }
    // Standard input has ended: stay as it is until killed.
    loop {
        std::thread::park();
    }
}
