//! The app's own Chrome DevTools Protocol (CDP) client, over the pipe Chrome gets at its launch.

mod client;
pub mod commands {
    //! The CDP methods the app sends and the events it reads, 1 module per CDP domain.
    pub mod browser;
    pub mod runtime;
    pub mod target;
}
mod error;
#[cfg(unix)]
mod transport;

pub use client::{Client, Command, Event, EventKind, SessionId};
pub use error::CdpError;
#[cfg(unix)]
pub use transport::{Chrome, LaunchError, launch};
