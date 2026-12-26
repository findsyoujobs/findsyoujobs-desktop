//! A real HTTP server for tests that stands in for the application forms of employers. It serves the
//! pages in `fixtures/apply`, each at `/<system>/<scenario>/<any path>`, and keeps every form it
//! receives, byte for byte.

mod form;
mod server;

pub use form::{Sent, SentFile};
pub use server::FakeAts;
