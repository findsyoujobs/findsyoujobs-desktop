//! The candidate's mailbox, read-only (`coding-agent/specs/10-mail.md`): how the app reads it, what a
//! mail says, and which application it is about. This crate keeps nothing and changes nothing.

mod api;
pub mod gmail;
pub mod graph;
pub mod imap;
pub mod mailbox;
pub mod message;
pub mod oauth;
pub mod place;
pub mod senders;
pub mod sort;
mod tokens;
pub mod trust;

pub use tokens::company_key;
