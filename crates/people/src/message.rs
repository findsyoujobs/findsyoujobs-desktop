use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::budget::{Budget, Choices, Meter};

/// 1 thing the app wants from the site, and the address of the site.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// It starts with `https://` and has no slash at its end.
    pub origin: String,
    pub ask: Ask,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum Ask {
    /// The most the account may do in each window.
    Budgets { choices: Choices },
    /// Whether the candidate is signed in, and by which name.
    Session,
    /// Opens the sign-in page, and ends once the candidate is through.
    SignIn,
    /// The companies that a name could mean.
    Companies { name: String },
    /// People who work at a company now, from 1 page of the search: by the first role that finds somebody.
    /// An empty role finds anybody there.
    People {
        /// The handle of the company.
        company: String,
        roles: Vec<String>,
        page: u32,
    },
    /// 1 connection invite. With a note, the note goes with it.
    Invite {
        person: Person,
        note: Option<String>,
    },
    /// Whether an invite to this person is out.
    IsInvited { person: Person },
    /// 1 message to a person the candidate is connected to.
    Message { person: Person, text: String },
    /// Whether this text is the last one in the thread with this person.
    IsMessaged { person: Person, text: String },
    /// The newest conversations, and the people who accepted last.
    Inbox,
    /// What was said in the conversation that the inbox lists under this name.
    Thread { name: String },
}

/// A member, by the name their profile shows and the last part of its address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub handle: String,
    pub name: String,
}

/// What the module sends the app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FromModule {
    Progress { done: u32, of: u32 },
    Browser(Act),
    Result(Found),
    Error(Fault),
}

/// What the app sends the module.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToModule {
    /// How the last act went.
    Browser(Result<Value, Broke>),
    Cancel,
}

/// 1 act in the app's browser. The app runs it, and answers with what it read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub enum Act {
    /// Loads an address. The answer is an [`Arrival`].
    Open { url: String },
    /// What a script reads. It is a function that gets the app's page helpers.
    Read { script: String },
    /// The same, as soon as the script reads something.
    Await { script: String, who: Who },
    /// Clicks the 1 node that a script finds.
    Click { find: String, path: Vec<Move> },
    /// A click that can send the ask. With the mouse on the node, the app counts these and marks the ask as
    /// going out. Then the script runs again, and the press follows only if it still finds that node alone.
    /// If it does not, the app takes the count and the mark back. The page gets no event of a press that the
    /// script no longer finds a node for. The next ask waits `rest_ms` from the mark on. The app refuses
    /// when no count is left, and presses nothing then.
    Send {
        meters: Vec<Meter>,
        find: String,
        path: Vec<Move>,
        rest_ms: u64,
    },
    /// The page proves that the last click of this kind sent nothing, so the app takes back what it counted,
    /// the mark and the wait of the next ask. Another one has to follow.
    Unsent,
    /// Types in the 1 node that a script finds, in place of what it holds. The script runs again before the page
    /// gets a key. Once it no longer finds that node alone, or another one has the keyboard, the page gets none.
    /// The answer is the text that the node then holds. With no keys the node is left empty.
    Type { find: String, keys: Vec<Stroke> },
    /// Turns the mouse wheel.
    Wheel { turns: Vec<Turn> },
    /// Lets time pass.
    Rest { ms: u64 },
    /// Counts a read of the site.
    Spend { meter: Meter },
}

/// Who the module waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    Page,
    /// They may have to find a password or a phone first.
    Candidate,
}

/// Where a load ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub url: String,
    /// 0 when no server answered.
    pub status: u16,
}

/// 1 point of the mouse's way, measured on the line from where it is to where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Move {
    pub gap_ms: u64,
    pub along: f64,
    pub aside: f64,
}

/// 1 character, and the pause before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stroke {
    pub gap_ms: u64,
    pub character: char,
}

/// 1 event of the mouse wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub gap_ms: u64,
    pub down: i32,
}

/// Why an act did not go through.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "broke", rename_all = "snake_case")]
pub enum Broke {
    /// The site answered with an error.
    Status { status: u16 },
    /// No node, or more than 1, or one that the mouse can't reach.
    NoTarget { detail: String },
    /// The script found its node, and then something else, so the app stopped in the middle of the act.
    HeldBack { detail: String },
    /// The page never showed what an [`Act::Await`] waits for.
    TimedOut { detail: String },
    /// The network, the tab or the browser gave way.
    Lost { detail: String },
    /// The app allows no more of this now.
    Refused { detail: String },
}

/// What a request ended with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "found", rename_all = "snake_case")]
pub enum Found {
    Budgets {
        budgets: Vec<Budget>,
    },
    Session {
        name: String,
    },
    Companies {
        companies: Vec<Company>,
    },
    People {
        people: Vec<Card>,
    },
    Settled {
        outcome: Outcome,
        rest_ms: u64,
    },
    Inbox {
        talks: Vec<Talk>,
        accepted: Vec<String>,
    },
    Thread {
        lines: Vec<Line>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Company {
    pub handle: String,
    pub name: String,
    /// What the site says under the name, such as the trade and the city.
    pub about: String,
}

/// A person as the search page shows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub person: Person,
    /// 1, 2 or 3 steps from the candidate, or `None` when the card says nothing.
    pub degree: Option<u8>,
    pub headline: String,
    pub place: String,
    /// Whether an invite to this person waits for an answer already.
    pub is_invited: bool,
}

/// How a send ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    /// The site shows it.
    Sent,
    /// Nothing went out, and the site proves it.
    NotSent { why: Why },
    /// It may have gone out. Only another read can tell, never another send.
    Unconfirmed,
}

/// Why nothing went out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The person takes invites only from people who know their email.
    AsksForEmail,
    /// The profile offers no invite.
    NoInvite,
    /// An invite to them is out already.
    AlreadyInvited,
    AlreadyConnected,
    NotConnected,
    /// The name on their page can be another person's.
    AnotherName,
    /// The address of their page leads to another one now.
    ProfileMoved,
    /// The page changed the text before it went out.
    TextChanged,
    /// The thread has a text that nobody sent yet.
    DraftInTheWay,
    /// The site shows no trace of it.
    NotThere,
}

/// 1 conversation in the inbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Talk {
    pub name: String,
    pub last: String,
    pub is_ours: bool,
}

/// 1 message of a thread, the newest last.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub from: String,
    pub text: String,
}

/// Why the site stopped the module, or the module stopped itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "fault", rename_all = "snake_case")]
pub enum Fault {
    SignedOut,
    /// The site asks the candidate to prove who they are.
    Checkpoint,
    /// HTTP 429 or 999.
    Throttled,
    /// The site takes no more sends of this kind for now.
    LimitReached {
        for_ms: Option<u64>,
    },
    /// The site limits the account.
    Restricted {
        for_ms: Option<u64>,
        is_final: bool,
    },
    /// The person's page is closed to the candidate, or gone.
    PersonGone,
    /// The chat that stands open is not with the person alone. Nothing went out.
    WrongChat {
        wanted: String,
    },
    /// The invite form shows a text that no known form has. Nothing went out.
    UnknownText {
        text: String,
    },
    /// The page has not what it had when the module was written.
    PageChanged {
        wanted: String,
    },
    /// The page never showed this, however long the app waited.
    TimedOut {
        wanted: String,
    },
    /// Another try can work.
    Transient {
        detail: String,
    },
    /// The app allows no more of this now.
    Refused {
        detail: String,
    },
    Cancelled,
}
