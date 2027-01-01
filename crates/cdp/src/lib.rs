//! The app's own Chrome DevTools Protocol (CDP) client, over the pipe Chrome gets at its launch.

mod client;
pub mod commands {
    //! The CDP methods the app sends and the events it reads, 1 module per CDP domain.
    pub mod accessibility;
    pub mod browser;
    pub mod dom;
    pub mod emulation;
    pub mod fetch;
    pub mod input;
    pub mod network;
    pub mod page;
    pub mod runtime;
    pub mod target;
}
mod error;
mod pace;
pub mod page;
mod transport;

pub use client::{Client, Command, Event, EventKind, SessionId};
pub use error::CdpError;
pub use pace::pace;
pub use transport::{Chrome, LaunchError, Process, launch};
