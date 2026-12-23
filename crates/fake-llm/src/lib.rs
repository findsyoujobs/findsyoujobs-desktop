//! A real HTTP server for tests that stands in for an LLM provider. It replays the replies in
//! `fixtures/llm/recorded`, or the ones a test scripts, and logs every request it receives.

mod recording;
mod reply;
mod server;

pub use recording::{Recording, recorded_folder};
pub use reply::Reply;
pub use server::{FakeLlm, Received};
