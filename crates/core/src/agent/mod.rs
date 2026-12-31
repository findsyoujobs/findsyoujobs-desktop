//! Casey, the chat agent, who works with the app's own actions
//! (`coding-agent/specs/13-chat-agent.md`).

pub mod chats;
pub mod reply;

/// What Casey is told before every turn. The first 2 forms of a reply, the 8 calls, and the rules on
/// invented facts and on interviews come from the old app's `sidecar/app/chat/agent.py`
/// (`THIRD_PARTY_NOTICES.md`).
pub const SYSTEM: &str = include_str!("system.md");

/// The most tools that 1 turn runs.
pub const MOST_CALLS: usize = 8;
