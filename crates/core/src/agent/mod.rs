//! Casey, the chat agent, who works with the app's own actions
//! (`coding-agent/specs/13-chat-agent.md`).

pub mod change;
pub mod chats;
pub mod nudges;
pub mod plan;
mod prompt;
pub mod reply;
mod step;
pub(crate) mod tools;
pub mod turn;

/// What Casey is told before every turn. The first 2 forms of a reply, the 8 calls, and the rules on
/// invented facts and on interviews come from the old app's `sidecar/app/chat/agent.py`
/// (`THIRD_PARTY_NOTICES.md`).
pub const SYSTEM: &str = include_str!("system.md");

/// The most tools that 1 turn runs.
pub const MOST_CALLS: u32 = 8;
