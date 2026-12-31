//! Casey's chats (`coding-agent/specs/13-chat-agent.md` section 5.2).

/// What a chat lets Casey do on its own. A level only narrows what the autopilot switches allow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Autopilot,
    /// Plans, tailors and fills, and sends no invite, message or application.
    NoSending,
    /// Reads the user's data and writes documents. Opens no site.
    ReadOnly,
}
