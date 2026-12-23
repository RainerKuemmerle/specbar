//! Why the bar stopped.

use std::fmt;
use std::io;

use wayland_client::ConnectError;

#[derive(Debug)]
pub enum Error {
    /// The event loop could not be set up.
    Setup(io::Error),
    /// There is no compositor to connect to.
    Connect(ConnectError),
    /// The connection failed, including by a protocol error. Holds the cause.
    Lost(String),
    /// The compositor lacks a protocol that a bar needs.
    Missing(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Setup(cause) => write!(f, "cannot set up the event loop: {cause}"),
            Self::Connect(cause) => {
                write!(f, "cannot connect to the Wayland compositor: {cause}")
            }
            Self::Lost(cause) => write!(f, "lost the Wayland connection: {cause}"),
            Self::Missing(name) => write!(f, "the compositor does not offer {name}"),
        }
    }
}

impl std::error::Error for Error {}
