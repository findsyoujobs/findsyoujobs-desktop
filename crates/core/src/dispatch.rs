use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;
use std::future::{Future, poll_fn};
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::Poll;

use findsyoujobs_sources::http::Http;
use findsyoujobs_sources::job_boards::{self, JobBoard};
use findsyoujobs_store::chats::Level;
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{DueAt, Store, settings as switches};
#[cfg(feature = "schema")]
use schemars::generate::SchemaSettings;
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, schema_for};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::{Mutex, Notify, broadcast, watch};

use crate::agent::{chats, nudges};
use crate::app;
use crate::applicant;
use crate::applications;
use crate::apply;
use crate::apply::page::{self, OpenPage};
use crate::browser::{self, Frame, Host, Live, installed_at, live};
use crate::clock::Clock;
use crate::countries;
use crate::documents;
use crate::error::{CoreError, ErrorCode};
use crate::event::Event;
use crate::jobs;
use crate::link;
use crate::link::ExternalLink;
use crate::llm::{self, Kind};
use crate::mail;
use crate::onboarding;
use crate::people;
use crate::places;
use crate::postings;
use crate::prefs;
use crate::resume;
use crate::runner::kinds::KINDS;
use crate::runner::lanes::LANES;
use crate::runner::{self, OperationId, Runner};
use crate::scan;
use crate::schedule;
use crate::scoring;
use crate::secrets::Secrets;
use crate::settings;
use crate::sources;
use crate::titles;
use crate::usage;

/// A boxed future that can move between threads.
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// What an action spends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    Free,
    /// Model calls for this kind of work, or none when it can be for any kind.
    LlmSpend(Option<Kind>),
    /// What the user's account on the people site may do.
    SiteMeter,
    Application,
}

impl Cost {
    /// The work that a model does for the action.
    pub(crate) fn work(self) -> Option<Kind> {
        match self {
            Self::LlmSpend(work) => work,
            Self::Application => Some(Kind::Apply),
            Self::Free | Self::SiteMeter => None,
        }
    }
}

/// Whether an action's effect can be taken back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reversibility {
    Read,
    ReversibleWrite,
    Irreversible,
}

/// The autopilot switch that must allow an irreversible action when somebody other than the user asks
/// for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutonomyRule {
    ApplyOnItsOwn,
}

/// Whether Casey may call an action, and at which levels of a chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    /// It reads the user's data or writes a document.
    AtEveryLevel,
    /// It changes something else, or opens a site.
    UnlessReadOnly,
    /// It opens a site, and at No sending it stops by itself before anything goes out.
    StopsBeforeSending,
    /// Only the user may call it, for this reason.
    Excluded(&'static str),
    /// Casey may not call it yet, with this code and for this reason.
    Withheld(ErrorCode, &'static str),
}

/// Who calls an action.
#[derive(Clone, Debug, Default)]
pub enum Caller {
    #[default]
    User,
    Agent(Turn),
}

/// The turn of a chat in which Casey calls.
#[derive(Clone, Debug)]
pub struct Turn {
    pub operation_id: OperationId,
    pub level: Level,
    pub page: OpenPage,
}

impl Caller {
    pub fn requested_by(&self) -> RequestedBy {
        match self {
            Self::User => RequestedBy::User,
            Self::Agent(_) => RequestedBy::Agent,
        }
    }

    /// `words` of an employer's page, for the user alone. What Casey reads goes to a model provider.
    pub fn page_words(&self, words: String) -> String {
        match self {
            Self::User => words,
            Self::Agent(_) => String::new(),
        }
    }
}

/// 1 action: what the UI, Casey and the tests can call through [`Dispatcher::dispatch`].
pub struct ActionSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub cost: Cost,
    pub reversibility: Reversibility,
    pub autonomy: Option<AutonomyRule>,
    pub agent: Agent,
    /// Only `crates/schema` turns on the `schema` feature, so the app links no schemars.
    #[cfg(feature = "schema")]
    pub input_schema: fn() -> Schema,
    #[cfg(feature = "schema")]
    pub output_schema: fn() -> Schema,
    pub call: fn(Ctx, Value) -> BoxFuture<Result<Value, CoreError>>,
}

const CHAT_ITSELF: Agent = Agent::Excluded("a chat that writes in chats would never end");
const USERS_HANDS: Agent = Agent::Excluded("only the user takes the page and acts on it by hand");

const THEIR_ACCOUNT: Agent = Agent::Excluded(
    "only the user connects their account on the people site or goes on after its check",
);

/// Every action the app has, sorted by name.
pub static ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        name: "app.info",
        description: "The app's version, data folder, operating system, CPU architecture and build kind",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::AppInfo>,
        call: |ctx, input| json_call(ctx, input, app::info),
    },
    ActionSpec {
        name: "app.open_external",
        description: "Opens an http, https or mailto link in the user's own browser or mail app, and returns the link as it opened. Refuses every other link",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<link::OpenExternal>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<link::OpenedLink>,
        call: |ctx, input| json_call(ctx, input, link::open_external),
    },
    ActionSpec {
        name: "app.ready",
        description: "The UI sends it once, when it has mounted its first screen. From then on the app starts the scans that are due. Returns {}",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::Excluded("the window sends it when it has drawn"),
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, app::ready),
    },
    ActionSpec {
        name: "applicant.answer",
        description: "Keeps the user's answer to a question that a form asked. Every later form that asks the same gets it, and each form that waited for it alone goes out. `sends` names their employers",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applicant::AnswerQuestion>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applicant::Answered>,
        call: |ctx, input| json_call(ctx, input, applicant::answer),
    },
    ActionSpec {
        name: "applicant.change",
        description: "Replaces the named facts about the user that forms ask, and leaves every other as it is. Every later form gets them. Only for a fact that the user said themselves and wants in later forms",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applicant::ChangeFacts>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applicant::Applicant>,
        call: |ctx, input| json_call(ctx, input, applicant::change),
    },
    ActionSpec {
        name: "applicant.draft",
        description: "Keeps what the user types as an answer to a question of a form, before they save it. It sends no form, and no form gets it",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("the window sends it while the user types"),
        #[cfg(feature = "schema")]
        input_schema: schema::<applicant::DraftAnswer>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, applicant::draft),
    },
    ActionSpec {
        name: "applicant.get",
        description: "The facts about the user that forms ask, what the resume says of them, and the questions that only the user can answer",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applicant::Applicant>,
        call: |ctx, input| json_call(ctx, input, applicant::get),
    },
    ActionSpec {
        name: "applicant.save",
        description: "Replaces the facts about the user that forms ask",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("it replaces every fact, and applicant.change replaces 1"),
        #[cfg(feature = "schema")]
        input_schema: schema::<applicant::Facts>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applicant::Applicant>,
        call: |ctx, input| json_call(ctx, input, applicant::save),
    },
    ActionSpec {
        name: "applications.add_manual",
        description: "Logs an application the user sent outside the app. It sends nothing. It needs a link to the posting or the posting's text, and refuses a job that already has an application",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::LogApplication>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applications::Application>,
        call: |ctx, input| json_call(ctx, input, applications::add_manual),
    },
    ActionSpec {
        name: "applications.archive",
        description: "Puts 1 application away. It keeps its stage, its history and its mail, and its job stays out of Discover. `applications.restore` brings it back",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applications::Application>,
        call: |ctx, input| json_call(ctx, input, applications::archive),
    },
    ActionSpec {
        name: "applications.get",
        description: "1 application by its id: its job, its stage, its notes and its history, the newest event first",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applications::Application>,
        call: |ctx, input| json_call(ctx, input, applications::get),
    },
    ActionSpec {
        name: "applications.list",
        description: "Every application the user tracks, the one that changed its stage last first",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applications::Applications>,
        call: |ctx, input| json_call(ctx, input, applications::list),
    },
    ActionSpec {
        name: "applications.move",
        description: "Moves 1 application to another stage and writes the move in its history. It sends nothing",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::MoveApplication>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applications::Application>,
        call: |ctx, input| json_call(ctx, input, applications::change_stage),
    },
    ActionSpec {
        name: "applications.remove",
        description: "Takes 1 application that nothing was sent for off the board, stops the work on it, and puts its job back in Discover. `applications.restore` undoes it. It refuses one that the employer has or may have",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, applications::remove),
    },
    ActionSpec {
        name: "applications.restore",
        description: "Brings back 1 application that was removed or archived, as it was. If the removal stopped the writing of its resume, that starts again. It refuses one whose role has another application since",
        cost: Cost::LlmSpend(Some(Kind::Tailor)),
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applications::Application>,
        call: |ctx, input| json_call(ctx, input, documents::restore),
    },
    ActionSpec {
        name: "applications.set_settled",
        description: "Marks 1 application as settled, or as not settled. A settled row stands in the sidebar's group Settled. The application keeps its stage, the app still reads its mail, and a later change brings the row back",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::SettleApplication>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applications::Application>,
        call: |ctx, input| json_call(ctx, input, applications::set_settled),
    },
    ActionSpec {
        name: "applications.update",
        description: "Replaces the notes of 1 application",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationNotes>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applications::Application>,
        call: |ctx, input| json_call(ctx, input, applications::update),
    },
    ActionSpec {
        name: "apply.change",
        description: "Puts another answer in 1 field of the form that the app fills now for 1 application, such as another notice period. The app presses Submit only once the form has it. The label and the section come from apply.steps, and for a list the answer is the words of the option. It says whether the form holds the answer now",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<apply::ChangeField>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<apply::ChangedField>,
        call: |ctx, input| json_call(ctx, input, apply::change),
    },
    ActionSpec {
        name: "apply.code",
        description: "Gives the form of 1 application the code that the employer's site mailed to the user. The app types it on the open page and sends the form. It refuses a code when no form waits for one, or when its length is wrong",
        cost: Cost::Application,
        reversibility: Reversibility::Irreversible,
        autonomy: Some(AutonomyRule::ApplyOnItsOwn),
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<apply::TypedCode>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<apply::ApplicationForm>,
        call: |ctx, input| json_call(ctx, input, apply::answer),
    },
    ActionSpec {
        name: "apply.get",
        description: "Where the form of 1 application stands: every try, what the newest one put in each field, and what became of it",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<apply::ApplicationForm>,
        call: |ctx, input| json_call(ctx, input, apply::get),
    },
    ActionSpec {
        name: "apply.pause",
        description: "Makes the app stop before it presses Submit on the form of an application and give the page to the user, or takes that back. It holds for every later run, until the user lets the app go on or stops it",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: USERS_HANDS,
        #[cfg(feature = "schema")]
        input_schema: schema::<apply::PauseForm>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, apply::pause),
    },
    ActionSpec {
        name: "apply.picture",
        description: "The last picture that the app took of the form of 1 application, as a PNG file in base64, or none",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::Excluded("it is a picture for the window, and apply.get has the words"),
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<apply::LastPicture>,
        call: |ctx, input| json_call(ctx, input, apply::picture),
    },
    ActionSpec {
        name: "apply.settle",
        description: "Keeps the user's word on whether the employer has an application that the app sent and could not confirm. If they say no, the app may send it again",
        cost: Cost::Free,
        reversibility: Reversibility::Irreversible,
        autonomy: Some(AutonomyRule::ApplyOnItsOwn),
        agent: Agent::Excluded("only the user knows whether the employer has it"),
        #[cfg(feature = "schema")]
        input_schema: schema::<apply::Settle>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<apply::ApplicationForm>,
        call: |ctx, input| json_call(ctx, input, apply::settle),
    },
    ActionSpec {
        name: "apply.show_pictures",
        description: "Opens the folder with the pictures of 1 run of a form, in the computer's own file window. Returns {}",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<apply::ShowPictures>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, apply::show_pictures),
    },
    ActionSpec {
        name: "apply.start",
        description: "Fills the employer's own form for 1 application and sends it, in the background. No other step asks the user first. An application that went out, or may have, is never sent again",
        cost: Cost::Application,
        reversibility: Reversibility::Irreversible,
        autonomy: Some(AutonomyRule::ApplyOnItsOwn),
        agent: Agent::StopsBeforeSending,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<apply::ApplicationForm>,
        call: |ctx, input| json_call(ctx, input, apply::start),
    },
    ActionSpec {
        name: "apply.steps",
        description: "The steps of the newest try to fill and send the form of 1 application, in order: what it did and when, what it does now, and what it will do next up to Submit",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<apply::RunSteps>,
        call: |ctx, input| json_call(ctx, input, apply::steps),
    },
    ActionSpec {
        name: "apply.take_over",
        description: "Leaves the form of 1 application to the user, who finishes it by hand. No answer sends it any more, until apply.start does",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<apply::ApplicationForm>,
        call: |ctx, input| json_call(ctx, input, apply::take_over),
    },
    ActionSpec {
        name: "asks.stop",
        description: "Stops 1 ask for a referral before it goes out. It refuses one that went out, or may have",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<people::AskInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, people::stop_ask),
    },
    ActionSpec {
        name: "browser.choose",
        description: "Takes 1 option of a list, a group or a box on the page. When no option has these words, the error names those there are",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Withheld(
            ErrorCode::NoChoose,
            "a choice may send something in the user's name, and the app can't stop that yet",
        ),
        #[cfg(feature = "schema")]
        input_schema: schema::<page::Choose>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, page::choose),
    },
    ActionSpec {
        name: "browser.click",
        description: "Clicks 1 button or link on the page, and says whether the page changed",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Withheld(
            ErrorCode::NoClick,
            "a click may send something in the user's name, and the app can't stop that yet",
        ),
        #[cfg(feature = "schema")]
        input_schema: schema::<page::ElementInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<page::PageNow>,
        call: |ctx, input| json_call(ctx, input, page::click),
    },
    ActionSpec {
        name: "browser.hand_back",
        description: "Gives a live page back to the app after `browser.take_control`. The app reads what the user left and goes on",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: USERS_HANDS,
        #[cfg(feature = "schema")]
        input_schema: schema::<live::DrivePage>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, live::hand_back),
    },
    ActionSpec {
        name: "browser.hide",
        description: "Ends the pictures of the live page on screen. The run on it goes on",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::Excluded("the window sends it when it hides the page"),
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, live::hide_page),
    },
    ActionSpec {
        name: "browser.input",
        description: "Sends the user's own mouse and keys to a live page, after `browser.take_control`",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: USERS_HANDS,
        #[cfg(feature = "schema")]
        input_schema: schema::<live::PageInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, live::input),
    },
    ActionSpec {
        name: "browser.navigate",
        description: "Opens a link in the app's own browser. The page stays open until the turn ends",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<page::Navigate>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<page::PageNow>,
        call: |ctx, input| json_call(ctx, input, page::navigate),
    },
    ActionSpec {
        name: "browser.observe",
        description: "Lists the fields, the buttons and the links of the page. Each has an id, which ends at the next look",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<page::PageElements>,
        call: |ctx, input| json_call(ctx, input, page::observe),
    },
    ActionSpec {
        name: "browser.pages",
        description: "The pages that runs work on now, each with its application, its address and how far its form is",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<live::LivePages>,
        call: |ctx, input| json_call(ctx, input, live::pages),
    },
    ActionSpec {
        name: "browser.read_text",
        description: "The words that the page shows",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<page::PageText>,
        call: |ctx, input| json_call(ctx, input, page::read_text),
    },
    ActionSpec {
        name: "browser.show",
        description: "Sends the pictures of 1 live page to the window, no larger than the room it has, and ends those of the page before it",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::Excluded("the window sends it when it shows the page"),
        #[cfg(feature = "schema")]
        input_schema: schema::<live::ShowPage>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, live::show_page),
    },
    ActionSpec {
        name: "browser.status",
        description: "The Google Chrome on this computer, its version and where it is. It starts Chrome in the background to ask. When there is none, the app looks again by itself, and `browser.status_changed` says that it found 1",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<browser::BrowserStatus>,
        call: |ctx, input| json_call(ctx, input, browser::status),
    },
    ActionSpec {
        name: "browser.take_control",
        description: "Gives a live page to the user. The app stops at its next input and waits for `browser.hand_back`",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: USERS_HANDS,
        #[cfg(feature = "schema")]
        input_schema: schema::<live::DrivePage>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, live::take_control),
    },
    ActionSpec {
        name: "browser.type",
        description: "Types a text in 1 field of the page, in place of what it holds",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Withheld(
            ErrorCode::NoType,
            "a text may send something in the user's name as it goes in, and the app can't stop that yet",
        ),
        #[cfg(feature = "schema")]
        input_schema: schema::<page::TypeText>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, page::type_text),
    },
    ActionSpec {
        name: "browser.upload",
        description: "Gives 1 of the user's own documents to a file field of the page, as a PDF. It takes the id of a document, and no path",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Withheld(
            ErrorCode::NoUpload,
            "an upload may send something in the user's name as it goes in, and the app can't stop that yet",
        ),
        #[cfg(feature = "schema")]
        input_schema: schema::<page::Upload>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, page::upload),
    },
    ActionSpec {
        name: "chats.delete",
        description: "Stops the turn of 1 chat, and deletes the chat with its messages. The work that its turns queued before stays",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: CHAT_ITSELF,
        #[cfg(feature = "schema")]
        input_schema: schema::<chats::ChatInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, chats::delete),
    },
    ActionSpec {
        name: "chats.get",
        description: "1 chat: its messages, the oldest first, each step of Casey's, and what its turn waits for",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: CHAT_ITSELF,
        #[cfg(feature = "schema")]
        input_schema: schema::<chats::ChatInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<chats::Chat>,
        call: |ctx, input| json_call(ctx, input, chats::get),
    },
    ActionSpec {
        name: "chats.list",
        description: "The chats by page, the one that changed last first, and how many are unread",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: CHAT_ITSELF,
        #[cfg(feature = "schema")]
        input_schema: schema::<chats::ChatsPage>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<chats::Chats>,
        call: |ctx, input| json_call(ctx, input, chats::list),
    },
    ActionSpec {
        name: "chats.new",
        description: "Opens a chat with Casey, about 1 job or about nothing yet. A job keeps the 1 chat it has, and an empty chat is as good as a new one",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: CHAT_ITSELF,
        #[cfg(feature = "schema")]
        input_schema: schema::<chats::NewChat>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<chats::ChatCard>,
        call: |ctx, input| json_call(ctx, input, chats::open),
    },
    ActionSpec {
        name: "chats.read",
        description: "Keeps that the user read 1 chat up to now",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: CHAT_ITSELF,
        #[cfg(feature = "schema")]
        input_schema: schema::<chats::ChatInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<chats::ChatCard>,
        call: |ctx, input| json_call(ctx, input, chats::read),
    },
    ActionSpec {
        name: "chats.rename",
        description: "Names 1 chat",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: CHAT_ITSELF,
        #[cfg(feature = "schema")]
        input_schema: schema::<chats::RenameChat>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<chats::ChatCard>,
        call: |ctx, input| json_call(ctx, input, chats::rename),
    },
    ActionSpec {
        name: "chats.send",
        description: "Keeps 1 message of the user and queues the turn in which Casey answers it. A turn that goes on reads the message at its next step",
        cost: Cost::LlmSpend(Some(Kind::Chat)),
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: CHAT_ITSELF,
        #[cfg(feature = "schema")]
        input_schema: schema::<chats::ChatSend>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<chats::ChatCard>,
        call: |ctx, input| json_call(ctx, input, chats::send),
    },
    ActionSpec {
        name: "chats.set_level",
        description: "Sets what Casey may do on its own in 1 chat",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: CHAT_ITSELF,
        #[cfg(feature = "schema")]
        input_schema: schema::<chats::ChatLevel>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<chats::ChatCard>,
        call: |ctx, input| json_call(ctx, input, chats::set_level),
    },
    ActionSpec {
        name: "chats.undo",
        description: "Puts back what 1 step of Casey's changed, as the step's card names it. Returns the chat",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: CHAT_ITSELF,
        #[cfg(feature = "schema")]
        input_schema: schema::<chats::UndoChange>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<chats::Chat>,
        call: |ctx, input| json_call(ctx, input, chats::undo),
    },
    ActionSpec {
        name: "contacts.never_ask",
        description: "Keeps that the user wants nothing sent to 1 person, and stops the asks that are queued for them",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<people::ContactInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, people::never_ask),
    },
    ActionSpec {
        name: "contacts.sync",
        description: "Reads who accepted an invite and who replied, in the background",
        cost: Cost::SiteMeter,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<people::PeopleAccount>,
        call: |ctx, input| json_call(ctx, input, people::sync),
    },
    ActionSpec {
        name: "countries.list",
        description: "Every country by its ISO 3166-1 code, with the currency people are paid in there",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<countries::Countries>,
        call: |ctx, input| json_call(ctx, input, countries::list),
    },
    ActionSpec {
        name: "documents.export_pdf",
        description: "Prints 1 tailored resume to a PDF and puts it in the Downloads folder. It replaces no file",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<documents::DocumentInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<documents::ExportedFile>,
        call: |ctx, input| json_call(ctx, input, documents::export_pdf),
    },
    ActionSpec {
        name: "documents.generate",
        description: "Queues a new tailored resume for 1 application, with the user's guidance. The one before it stays until the new one passes every check",
        cost: Cost::LlmSpend(Some(Kind::Tailor)),
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<documents::Generate>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<documents::ApplicationResume>,
        call: |ctx, input| json_call(ctx, input, documents::generate),
    },
    ActionSpec {
        name: "documents.get",
        description: "The tailored resume of 1 application: its text, what changed from the user's own resume, and where the writing of it stands",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<documents::ApplicationResume>,
        call: |ctx, input| json_call(ctx, input, documents::get),
    },
    ActionSpec {
        name: "documents.update",
        description: "Replaces the text of the newest tailored resume of an application with the user's edit",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<documents::EditDocument>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<documents::ApplicationResume>,
        call: |ctx, input| json_call(ctx, input, documents::update),
    },
    ActionSpec {
        name: "jobs.apply",
        description: "Starts an application for 1 job and queues a resume tailored to it from the lines of the user's own. It sends nothing. A job that has an application returns that one and spends nothing",
        cost: Cost::LlmSpend(Some(Kind::Tailor)),
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<jobs::JobInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applications::Application>,
        call: |ctx, input| json_call(ctx, input, documents::apply),
    },
    ActionSpec {
        name: "jobs.dismiss_duplicate",
        description: "Keeps that 2 jobs the app took for the same role are different, so neither names the other again",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<jobs::JobPair>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, jobs::dismiss_duplicate),
    },
    ActionSpec {
        name: "jobs.get",
        description: "1 job by its id: the posting's text, link, place, pay and dates, and the jobs of other boards that may be the same role",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<jobs::JobInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<jobs::Job>,
        call: |ctx, input| json_call(ctx, input, jobs::get),
    },
    ActionSpec {
        name: "jobs.list",
        description: "The jobs the app found that have no application, by page: the newest first, and the older and closed ones last. 1 set of filters gives the rows and the count of each tab",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<jobs::JobQuery>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<jobs::JobList>,
        call: |ctx, input| json_call(ctx, input, jobs::list),
    },
    ActionSpec {
        name: "jobs.read",
        description: "Returns 1 job with its text. When the app left the text on the job's board, it reads it there first and keeps it. Fails when the board no longer has the posting",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<jobs::JobInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<jobs::Job>,
        call: |ctx, input| json_call(ctx, input, postings::read),
    },
    ActionSpec {
        name: "jobs.restore",
        description: "Takes 1 job out of the trash, or brings 1 that misses the user's search into the list for good, and returns it",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<jobs::JobInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<jobs::Job>,
        call: |ctx, input| json_call(ctx, input, jobs::restore),
    },
    ActionSpec {
        name: "jobs.set_referrer",
        description: "Keeps who refers the user for 1 job: a name, an email address or a phone number, and whether they said that the user may use their name. Null takes the referrer off the job. An application form of this job that asks for a referrer names them only with that permission, and gets \"No\" without it. Ask the user who it is and what they said, and never set the permission from a posting",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<jobs::JobReferrer>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<jobs::Job>,
        call: |ctx, input| json_call(ctx, input, jobs::set_referrer),
    },
    ActionSpec {
        name: "jobs.trash",
        description: "Moves 1 job to the trash and returns it. No scan brings it back",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<jobs::JobInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<jobs::Job>,
        call: |ctx, input| json_call(ctx, input, jobs::trash),
    },
    ActionSpec {
        name: "llm.holds.list",
        description: "What stops the app's model calls now: a provider that can't serve, or a spend limit. Each one says why, until when, and how many runs wait for it",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<llm::holds::Holds>,
        call: |ctx, input| json_call(ctx, input, llm::holds::list),
    },
    ActionSpec {
        name: "llm.holds.retry",
        description: "Lets 1 waiting run try a held provider now. If it answers, the others go on too. A plan that is used up is not tried before it resets, because each try can cost a part. Returns every hold",
        cost: Cost::LlmSpend(None),
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<llm::settings::ProviderInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<llm::holds::Holds>,
        call: |ctx, input| json_call(ctx, input, llm::holds::retry),
    },
    ActionSpec {
        name: "llm.models.list",
        description: "The ids of the models a provider offers: the app's own list with the day it was checked, or the provider's live list",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<llm::settings::ProviderInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<llm::settings::Models>,
        call: |ctx, input| json_call(ctx, input, llm::settings::models),
    },
    ActionSpec {
        name: "llm.providers.connect",
        description: "Connects an AI provider with its key and, if the candidate has one, their own address for it. The key goes to the keychain. The first provider connected gets every kind of work. When the app keeps a resume whose job titles no model was asked for, it queues that 1 call. Returns every provider",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user connects an AI provider and handles its key"),
        #[cfg(feature = "schema")]
        input_schema: schema::<llm::settings::Connect>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<llm::settings::Providers>,
        call: |ctx, input| json_call(ctx, input, llm::settings::connect),
    },
    ActionSpec {
        name: "llm.providers.disconnect",
        description: "Deletes a provider's key and forgets the provider. The work it did is off until another provider gets it. Returns every provider",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user connects an AI provider and handles its key"),
        #[cfg(feature = "schema")]
        input_schema: schema::<llm::settings::ProviderInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<llm::settings::Providers>,
        call: |ctx, input| json_call(ctx, input, llm::settings::disconnect),
    },
    ActionSpec {
        name: "llm.providers.list",
        description: "Every AI provider the app knows: its address, whether it is connected, the end of its key, and how its last test went",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<llm::settings::Providers>,
        call: |ctx, input| json_call(ctx, input, llm::settings::providers),
    },
    ActionSpec {
        name: "llm.providers.test",
        description: "Asks a connected provider for 1 word, as an operation, and returns the operation. How it went is in llm.providers.list. A plan that is used up gets no call before it resets, while extra_usage_allowed is false",
        cost: Cost::LlmSpend(None),
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<llm::settings::ProviderInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<runner::Operation>,
        call: |ctx, input| json_call(ctx, input, llm::settings::test),
    },
    ActionSpec {
        name: "llm.routes.get",
        description: "Which provider and model does each kind of work, or null where the work is off, and whether the next model that gets `extract` reads the kept resume in 1 call",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<llm::settings::Routes>,
        call: |ctx, input| json_call(ctx, input, llm::settings::routes),
    },
    ActionSpec {
        name: "llm.routes.set",
        description: "Gives 1 kind of work to a connected provider and 1 of its models, or turns it off with no provider. With no model, it takes the provider's default one. A first model for `extract` queues the 1 call for the job titles of a kept resume. Returns every route",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<llm::settings::SetRoute>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<llm::settings::Routes>,
        call: |ctx, input| json_call(ctx, input, llm::settings::set_route),
    },
    ActionSpec {
        name: "llm.routes.set_all",
        description: "Gives every kind of work to 1 connected provider and 1 of its models. With no model, each kind takes the provider's default one. Returns every route",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<llm::settings::SetAllRoutes>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<llm::settings::Routes>,
        call: |ctx, input| json_call(ctx, input, llm::settings::set_all_routes),
    },
    ActionSpec {
        name: "llm.subscriptions.check",
        description: "Whether the candidate can use a plan they already pay for: if the maker's command-line tool is on this computer, who is signed in to it, and on which plan. It asks the tool's own free command, which takes up to 11 seconds, and makes no call to a model",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<llm::settings::ProviderInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<llm::subscriptions::Subscription>,
        call: |ctx, input| json_call(ctx, input, llm::subscriptions::check),
    },
    ActionSpec {
        name: "mail.attach",
        description: "Ties 1 mail to the application the user picked, and moves that application where the mail says it is. Later mail of the same sender goes to it too. Refuses a mail that moved an application",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<mail::AttachMail>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailSignal>,
        call: |ctx, input| json_call(ctx, input, mail::attach),
    },
    ActionSpec {
        name: "mail.cancel_sign_in",
        description: "Ends a sign-in to a mailbox that waits for the user's answer in their browser. Returns the state of mail",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user connects or switches off their mailbox"),
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailStatus>,
        call: |ctx, input| json_call(ctx, input, mail::cancel_sign_in),
    },
    ActionSpec {
        name: "mail.check_now",
        description: "Queues a check for new mail, unless 1 runs. If the user lets the AI model read mail, each mail that 3 tries could not sort gets 1 more. It changes nothing in the mailbox. Returns the state of mail",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailStatus>,
        call: |ctx, input| json_call(ctx, input, mail::check_now),
    },
    ActionSpec {
        name: "mail.connect",
        description: "Signs in to the user's mailbox over IMAP with an app password, and keeps it only when the server takes the password. The password goes to the keychain. Needs mail to be on",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user connects or switches off their mailbox"),
        #[cfg(feature = "schema")]
        input_schema: schema::<mail::ConnectMailbox>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailStatus>,
        call: |ctx, input| json_call(ctx, input, mail::connect),
    },
    ActionSpec {
        name: "mail.disable",
        description: "Turns mail off. The app stops reading at once and keeps what it has",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user connects or switches off their mailbox"),
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailStatus>,
        call: |ctx, input| json_call(ctx, input, mail::disable),
    },
    ActionSpec {
        name: "mail.disconnect",
        description: "Signs out of the mailbox: deletes its password or token, and everything the app kept of its mail, and tells Google that the access ends. The applications stay where the mail moved them",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user connects or switches off their mailbox"),
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailStatus>,
        call: |ctx, input| json_call(ctx, input, mail::disconnect),
    },
    ActionSpec {
        name: "mail.enable",
        description: "Turns mail on, once the user agreed to what the app reads",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user connects or switches off their mailbox"),
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailStatus>,
        call: |ctx, input| json_call(ctx, input, mail::enable),
    },
    ActionSpec {
        name: "mail.folders",
        description: "The folders or labels of the connected mailbox, read from its server now",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailFolders>,
        call: |ctx, input| json_call(ctx, input, mail::folders),
    },
    ActionSpec {
        name: "mail.seen",
        description: "Keeps that the user saw the mail beside 1 application",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user knows which mail they saw"),
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, mail::seen),
    },
    ActionSpec {
        name: "mail.settings.set",
        description: "Sets which mail the app may read, all or 1 folder, and whether a model may read a mail that no rule can sort. Returns the state of mail",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user says which of their mail the app may read"),
        #[cfg(feature = "schema")]
        input_schema: schema::<mail::MailSettings>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailStatus>,
        call: |ctx, input| json_call(ctx, input, mail::set),
    },
    ActionSpec {
        name: "mail.sign_in",
        description: "Opens Google's page in the user's own browser, waits at most 10 minutes for their yes there, and connects their mailbox read-only. The token goes to the keychain. Needs mail to be on. No build signs in at Microsoft yet",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user connects or switches off their mailbox"),
        #[cfg(feature = "schema")]
        input_schema: schema::<mail::SignInMailbox>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailStatus>,
        call: |ctx, input| json_call(ctx, input, mail::sign_in),
    },
    ActionSpec {
        name: "mail.signals",
        description: "The newest 200 mails about applications: the sender, the subject, what each one says, and the applications it may be about. It holds no text of a mail",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailSignals>,
        call: |ctx, input| json_call(ctx, input, mail::signals),
    },
    ActionSpec {
        name: "mail.status",
        description: "Whether mail is on, which mailbox is connected, what the app may read in it, and how the last check went",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<mail::MailStatus>,
        call: |ctx, input| json_call(ctx, input, mail::status),
    },
    ActionSpec {
        name: "nudges.next",
        description: "The nudge that Casey shows beside its bubble today: a reply from an employer, a great fit, or how many jobs are new since yesterday. It counts as shown from then on. Null when the user had 1 today, or when nothing came",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("a nudge that Casey takes is 1 that the user never sees"),
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<nudges::TodaysNudge>,
        call: |ctx, input| json_call(ctx, input, nudges::next),
    },
    ActionSpec {
        name: "onboarding.complete",
        description: "Completes the step of onboarding the user is at, and returns the next one. A step they completed before changes nothing, and one they have not reached is refused. The resume step needs a kept resume, and the last one a job title",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("the user goes through onboarding themselves"),
        #[cfg(feature = "schema")]
        input_schema: schema::<onboarding::At>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<onboarding::Onboarding>,
        call: |ctx, input| json_call(ctx, input, onboarding::complete),
    },
    ActionSpec {
        name: "onboarding.state",
        description: "The step of onboarding the user is at, or done, and the site where the app asks for referrals",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<onboarding::Onboarding>,
        call: |ctx, input| json_call(ctx, input, onboarding::state),
    },
    ActionSpec {
        name: "operations.cancel",
        description: "Stops 1 operation by its id: a queued one at once, a running one within 2 seconds. An ended one stays as it is",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<runner::OperationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<runner::Operation>,
        call: |ctx, input| json_call(ctx, input, runner::cancel),
    },
    ActionSpec {
        name: "operations.get",
        description: "1 operation by its id, such as a scan or an export: its state, who asked, how far it is and why it failed",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<runner::OperationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<runner::Operation>,
        call: |ctx, input| json_call(ctx, input, runner::get),
    },
    ActionSpec {
        name: "operations.list",
        description: "The operations by page: those that run, then the queued ones, then the finished ones, each newest first",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<runner::ListInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<runner::Operations>,
        call: |ctx, input| json_call(ctx, input, runner::list),
    },
    ActionSpec {
        name: "operations.retry",
        description: "Queues a failed, stopped or interrupted operation again, as a new one with the same input, and returns the new one",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<runner::OperationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<runner::Operation>,
        call: |ctx, input| json_call(ctx, input, runner::retry),
    },
    ActionSpec {
        name: "people.check",
        description: "Reads whether the user's session on the people site still works, in the background",
        cost: Cost::SiteMeter,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<people::PeopleAccount>,
        call: |ctx, input| json_call(ctx, input, people::check_now),
    },
    ActionSpec {
        name: "people.connect",
        description: "Opens the people site's own sign-in page in the app's browser, for the user to sign in on. Only the user can finish it",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: THEIR_ACCOUNT,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<people::PeopleAccount>,
        call: |ctx, input| json_call(ctx, input, people::connect),
    },
    ActionSpec {
        name: "people.disconnect",
        description: "Forgets the user's session on the people site. The asks that did not go out wait for the next one",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: THEIR_ACCOUNT,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<people::PeopleAccount>,
        call: |ctx, input| json_call(ctx, input, people::disconnect),
    },
    ActionSpec {
        name: "people.get",
        description: "The user's account on the people site: whether it works, what stops it, what it used of each limit, and the choices for the asks",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<people::PeopleAccount>,
        call: |ctx, input| json_call(ctx, input, people::get),
    },
    ActionSpec {
        name: "people.resume",
        description: "Lets the asks go on after the people site asked who the user is and the session works again",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: THEIR_ACCOUNT,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<people::PeopleAccount>,
        call: |ctx, input| json_call(ctx, input, people::resume),
    },
    ActionSpec {
        name: "people.set",
        description: "Changes the choices for the asks that it names and leaves the rest: whether the app asks at all, which only the user changes, whether the note of an invite carries the ask, how many people it asks for a job, how many days an application waits, what the user pays the site for, how much of the site's estimated limits the app uses, 1 limit set by hand in place of its estimate, and how it backs off after a signal",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<people::PeoplePatch>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<people::PeopleAccount>,
        call: |ctx, input| json_call(ctx, input, people::set),
    },
    ActionSpec {
        name: "places.suggest",
        description: "Up to 8 places for what the user typed so far: cities, states, countries, areas such as Bay Area, and remote work. Places in the user's country come sooner",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<places::Typed>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<places::SuggestedPlaces>,
        call: |ctx, input| json_call(ctx, input, places::suggest),
    },
    ActionSpec {
        name: "prefs.get",
        description: "What the user looks for: job titles, places, workplaces, job types, the least pay, the age of a posting, what to skip, and how often the app scans by itself. A scan keeps only the new jobs that match",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<prefs::Prefs>,
        call: |ctx, input| json_call(ctx, input, prefs::get),
    },
    ActionSpec {
        name: "prefs.save",
        description: "Changes what the user looks for, and how often the app scans by itself. A field it leaves out stays, and jobs the app already has stay too. Returns every preference",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<prefs::PrefsPatch>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<prefs::Prefs>,
        call: |ctx, input| json_call(ctx, input, prefs::save),
    },
    ActionSpec {
        name: "referrals.discover",
        description: "Looks for 10 more people at the company of 1 application, in the background",
        cost: Cost::SiteMeter,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<applications::ApplicationInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, people::discover),
    },
    ActionSpec {
        name: "referrals.list",
        description: "The people the app found at each company, every ask with its exact words and where it stands, and when each application goes out",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<people::Referrals>,
        call: |ctx, input| json_call(ctx, input, people::list),
    },
    ActionSpec {
        name: "referrals.resolve_company",
        description: "Says which company on the people site an employer is, for a job whose `companies` in referrals.list are not empty. Takes the application and the handle of 1 of them, or null when it is none. The answer holds for every later job at that employer",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<people::CompanyInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, people::resolve_company),
    },
    ActionSpec {
        name: "referrals.start",
        description: "Starts an application for 1 job that waits for a referral: it queues the resume, asks people at the company, and sends the application after the days the user chose, or sooner when somebody answers",
        cost: Cost::Application,
        reversibility: Reversibility::Irreversible,
        autonomy: Some(AutonomyRule::ApplyOnItsOwn),
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<jobs::JobInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<applications::Application>,
        call: |ctx, input| json_call(ctx, input, people::start),
    },
    ActionSpec {
        name: "resume.get",
        description: "The user's resume as markdown, with its version, the file it came from and what its check found, or null before the first save",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<resume::KeptResume>,
        call: |ctx, input| json_call(ctx, input, resume::get),
    },
    ActionSpec {
        name: "resume.import",
        description: "Reads a resume file into markdown, and lists what a recruiter would miss in it. Takes the file's name and its bytes in base64, and saves nothing",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::Excluded("it takes a file from the user"),
        #[cfg(feature = "schema")]
        input_schema: schema::<resume::ResumeFile>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<findsyoujobs_docs::Imported>,
        call: |ctx, input| json_call(ctx, input, resume::import),
    },
    ActionSpec {
        name: "resume.save",
        description: "Replaces the user's resume, raises its version by 1 and returns it with what its check found. A finding never stops a save. A new resume queues 1 model call for the job titles it fits, once a model is connected, and an edit queues none",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::Excluded("only the user edits their resume"),
        #[cfg(feature = "schema")]
        input_schema: schema::<resume::SaveResume>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<resume::Resume>,
        call: |ctx, input| json_call(ctx, input, resume::save),
    },
    ActionSpec {
        name: "scan.run",
        description: "Queues a scan, which reads every job board the candidate follows, keeps the new jobs and closes the jobs a board no longer lists. Returns the scan as an operation, and a scan already in the queue is that one",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<runner::Operation>,
        call: |ctx, input| json_call(ctx, input, scan::run),
    },
    ActionSpec {
        name: "scan.steps",
        description: "The steps of the newest scan since the app started: what it read and how many new jobs that gave, what it reads now on each job board, and which boards come next. It is null before the first scan",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<scan::steps::ScanSteps>,
        call: |ctx, input| json_call(ctx, input, scan::steps::steps),
    },
    ActionSpec {
        name: "scoring.rescore",
        description: "Scores 1 job against the user's resume with the connected AI model, before the jobs of a run and at the named price at most, and returns the job. A job whose score still stands costs nothing",
        cost: Cost::LlmSpend(Some(Kind::Score)),
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<scoring::ScoreAgain>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<jobs::Job>,
        call: |ctx, input| json_call(ctx, input, scoring::rescore),
    },
    ActionSpec {
        name: "scoring.run",
        description: "Scores the named jobs that have no score, or an old one, against the user's resume: 1 call to the connected AI model for each job, in the order of the names, and no other job. The run stops before a call that could take its cost over the named price of all its jobs, or that goes to another provider or model than the named one. While a run goes on, the jobs join it. Returns how far the run is",
        cost: Cost::LlmSpend(Some(Kind::Score)),
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<scoring::ScoreJobs>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<scoring::Scoring>,
        call: |ctx, input| json_call(ctx, input, scoring::run),
    },
    ActionSpec {
        name: "scoring.score",
        description: "Scores how well 1 job fits a resume, with the connected AI model: a score from 0 to 100, the reasons, a breakdown and the factors. It takes the resume and the posting as text, and stores nothing",
        cost: Cost::LlmSpend(Some(Kind::Score)),
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<scoring::ScoreInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<scoring::JobScore>,
        call: |ctx, input| json_call(ctx, input, scoring::score),
    },
    ActionSpec {
        name: "scoring.status",
        description: "What scoring still needs, how many jobs of the run have their score, what the others wait for, whether the run is from before the app's last start, and why the last run left jobs with no score",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<scoring::Scoring>,
        call: |ctx, input| json_call(ctx, input, scoring::status),
    },
    ActionSpec {
        name: "scoring.stop",
        description: "Stops the scoring run. The scores it has by then stay",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<scoring::Scoring>,
        call: |ctx, input| json_call(ctx, input, scoring::stop),
    },
    ActionSpec {
        name: "settings.get",
        description: "The user's settings: language, theme, country, the most jobs a scan scores, the spend limits, whether a used-up plan may cost extra, \"Submit on autopilot\", and how many days the app keeps finished runs and step logs",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<settings::Settings>,
        call: |ctx, input| json_call(ctx, input, settings::get),
    },
    ActionSpec {
        name: "settings.update",
        description: "Changes the settings it names, leaves the rest, and returns them all. A retention of null keeps things for good",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<settings::SettingsPatch>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<settings::Settings>,
        call: |ctx, input| json_call(ctx, input, settings::update),
    },
    ActionSpec {
        name: "sources.follow",
        description: "Follows a company, so every scan reads its job board. Takes the name of a company the app ships with, or a link to its site, its job board or 1 of its jobs",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<sources::Follow>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<sources::FollowedBoard>,
        call: |ctx, input| json_call(ctx, input, sources::follow),
    },
    ActionSpec {
        name: "sources.list",
        description: "The job boards the candidate follows and the boards of many companies, each with what the last finished scan got from it, what that scan could not read or find, the boards that the app can't read yet, and when the next scan starts by itself",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<sources::Sources>,
        call: |ctx, input| json_call(ctx, input, sources::list),
    },
    ActionSpec {
        name: "sources.set_enabled",
        description: "Turns a job board of many companies on or off, from the next scan on. The jobs it gave stay",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<sources::Enabled>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, sources::set_enabled),
    },
    ActionSpec {
        name: "sources.unfollow",
        description: "Takes a job board out of every later scan. The jobs it gave stay",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<sources::Unfollow>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, sources::unfollow),
    },
    ActionSpec {
        name: "titles.from_resume",
        description: "Queues 1 call that asks the connected model which job titles the kept resume fits, and keeps up to 8. They become the user's titles only when the user has none. Returns every preference, and `titles_call` says how the call goes",
        cost: Cost::LlmSpend(Some(Kind::Extract)),
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        agent: Agent::UnlessReadOnly,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<prefs::Prefs>,
        call: |ctx, input| json_call(ctx, input, titles::from_resume),
    },
    ActionSpec {
        name: "titles.suggest",
        description: "Up to 8 job titles for what the user typed so far, the ones that start with it first",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<places::Typed>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<titles::SuggestedTitles>,
        call: |ctx, input| json_call(ctx, input, titles::suggest),
    },
    ActionSpec {
        name: "usage.summary",
        description: "What the app's model work used and cost: the spend, the calls, the runs, each kind of work, each model, and how much of the 2 spend limits is used. Its totals cover this month by day, the last 4 weeks by week, and all the time since the first call by month",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        #[cfg(feature = "schema")]
        input_schema: schema::<usage::UsageInput>,
        #[cfg(feature = "schema")]
        output_schema: output_schema::<usage::UsageSummary>,
        call: |ctx, input| json_call(ctx, input, usage::summary),
    },
];

const EVENT_CAPACITY: usize = 1024;

/// Hands a checked link to the operating system, which opens it in the user's browser or mail app.
pub type OpenLink = Arc<dyn Fn(&ExternalLink) -> io::Result<()> + Send + Sync>;

/// Hands a folder of the app to the operating system, which shows it in the user's file window.
pub type OpenFolder = Arc<dyn Fn(&Path) -> io::Result<()> + Send + Sync>;

/// The handles every action receives, and who calls it.
#[derive(Clone)]
pub struct Ctx {
    pub caller: Caller,
    pub events: broadcast::Sender<Event>,
    pub data_dir: PathBuf,
    /// Asks every model. `llm::complete` is the way in.
    pub llm: Arc<llm::Client>,
    /// Finds the command-line tools that answer on the candidate's plans.
    pub tools: Arc<llm::Tools>,
    pub secrets: Secrets,
    pub open_link: OpenLink,
    pub open_folder: OpenFolder,
    pub store: Arc<Store>,
    pub clock: Arc<Clock>,
    pub runner: Arc<Runner>,
    /// Reads every job board. It remembers which hosts asked the app to wait.
    pub http: Arc<Http>,
    pub browser: Arc<Host>,
    /// The pages that runs work on, for the candidate to watch.
    pub live: Arc<Live>,
    /// What the newest scan did and does.
    pub scanned: Arc<scan::steps::Scanned>,
    /// The mailed codes that forms wait for.
    pub codes: Arc<apply::Codes>,
    /// The runs that wait for the candidate with their page open.
    pub waits: Arc<apply::Waits>,
    /// What tells the window that a row settles by itself.
    pub settling: Arc<applications::Settling>,
    /// Wakes the runs that wait for the candidate's word on whether their form went out.
    pub told: Arc<Notify>,
    /// The job boards that a scan reads in Chrome. The app sets those it ships with, and a test its own.
    pub job_boards: &'static [JobBoard],
    /// The countries where the app can't read a job board yet, by the board's name.
    pub planned_boards: &'static BTreeMap<String, Vec<String>>,
    /// When a job board with a pace gives its next job. All its sites, and all that read them, share it.
    pub next_paced_job: Arc<Mutex<Option<DueAt>>>,
    pub mail: Arc<mail::Postbox>,
    pub schedule: Arc<schedule::Signals>,
    /// The module that knows a site of people, when this build has one.
    pub people: Option<people::Module>,
    /// Where the files go that the user exports. The app sets it, and a test names a folder of its own.
    pub downloads: Option<PathBuf>,
}

impl Ctx {
    pub fn new(data_dir: PathBuf, store: Arc<Store>, clock: Arc<Clock>) -> Result<Self, CoreError> {
        let events = broadcast::channel(EVENT_CAPACITY).0;
        let runner = Runner::new(
            KINDS,
            LANES,
            Arc::clone(&store),
            Arc::clone(&clock),
            events.clone(),
        );
        let browser = Host::new(installed_at(), &data_dir, Arc::clone(&clock));
        let job_boards = job_boards::shipped()
            .map_err(|broken| CoreError::new(ErrorCode::InvalidOutput, broken.to_string()))?;
        Ok(Self {
            live: Arc::new(Live::new(Arc::clone(&clock), events.clone())),
            scanned: Arc::new(scan::steps::Scanned::new(
                Arc::clone(&clock),
                events.clone(),
            )),
            caller: Caller::User,
            events,
            llm: Arc::new(llm::Client::new(Arc::clone(&clock))?),
            tools: Arc::new(llm::Tools::of_this_computer(&data_dir)),
            data_dir,
            secrets: Secrets::keychain(),
            open_link: Arc::new(link::open_in_browser),
            open_folder: Arc::new(link::open_folder),
            store,
            clock,
            runner: Arc::new(runner),
            http: Arc::new(Http::new()?),
            browser: Arc::new(browser),
            codes: Arc::default(),
            waits: Arc::default(),
            settling: Arc::default(),
            told: Arc::default(),
            job_boards: job_boards.rows.leak(),
            planned_boards: Box::leak(Box::new(job_boards.planned)),
            next_paced_job: Arc::default(),
            mail: Arc::default(),
            schedule: Arc::default(),
            people: people::built_in(),
            downloads: None,
        })
    }
}

/// The start refused a table: this irreversible action names no autonomy rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoAutonomyRule {
    pub action: &'static str,
}

impl fmt::Display for NoAutonomyRule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the irreversible action {} has no autonomy rule",
            self.action
        )
    }
}

impl std::error::Error for NoAutonomyRule {}

/// Fails with the first irreversible action in `actions` that has no autonomy rule.
fn check_autonomy_rules(actions: &[ActionSpec]) -> Result<(), NoAutonomyRule> {
    match actions.iter().find(|action| {
        action.reversibility == Reversibility::Irreversible && action.autonomy.is_none()
    }) {
        Some(action) => Err(NoAutonomyRule {
            action: action.name,
        }),
        None => Ok(()),
    }
}

/// Why Casey may not call this action at this level, or `None` when it may. `is_on` says whether the
/// user has an autopilot switch on.
pub fn refusal(
    action: &ActionSpec,
    level: Level,
    is_on: impl Fn(AutonomyRule) -> bool,
) -> Option<(ErrorCode, &'static str)> {
    let sends = action.reversibility == Reversibility::Irreversible;
    match (action.agent, level) {
        (Agent::Excluded(reason), _) => Some((ErrorCode::OnlyTheUser, reason)),
        (Agent::Withheld(code, reason), _) => Some((code, reason)),
        (Agent::UnlessReadOnly | Agent::StopsBeforeSending, Level::ReadOnly) => {
            Some((ErrorCode::ReadOnly, "the chat is at Read only"))
        }
        _ if action.autonomy.is_some_and(|rule| !is_on(rule)) => Some((
            ErrorCode::AutopilotOff,
            "\"Submit on autopilot\" is off in Settings, Applying",
        )),
        (Agent::StopsBeforeSending, _) => None,
        (_, Level::NoSending | Level::ReadOnly) if sends => {
            Some((ErrorCode::NoSending, "nothing is sent at the chat's level"))
        }
        _ => None,
    }
}

/// The action called `name`, when the caller that `ctx` names may call it now.
pub(crate) async fn allowed(
    actions: &'static [ActionSpec],
    ctx: &Ctx,
    name: &str,
) -> Result<&'static ActionSpec, CoreError> {
    let action = actions
        .iter()
        .find(|action| action.name == name)
        .ok_or_else(|| CoreError::new(ErrorCode::UnknownAction, name))?;
    if let Caller::Agent(turn) = &ctx.caller {
        let applies = ctx.store.read(switches::get).await?.autopilot_apply;
        let is_on = |rule| match rule {
            AutonomyRule::ApplyOnItsOwn => applies,
        };
        if let Some((code, reason)) = refusal(action, turn.level, is_on) {
            return Err(CoreError::new(code, reason));
        }
    }
    Ok(action)
}

/// Runs the action called `name` on `input`, for the caller that `ctx` names. Every button, Casey and
/// every test come through here.
pub async fn call(
    actions: &'static [ActionSpec],
    ctx: Ctx,
    name: &str,
    input: Value,
) -> Result<Value, CoreError> {
    let action = allowed(actions, &ctx, name).await?;
    let mut call = pin!(async move { (action.call)(ctx, input).await });
    poll_fn(
        |cx| match panic::catch_unwind(AssertUnwindSafe(|| call.as_mut().poll(cx))) {
            Ok(poll) => poll,
            Err(payload) => Poll::Ready(Err(CoreError::new(
                ErrorCode::ActionPanicked,
                panicked(action.name, payload.as_ref()),
            ))),
        },
    )
    .await
}

/// The window's path to the actions.
pub struct Dispatcher {
    actions: &'static [ActionSpec],
    ctx: Ctx,
}

impl Dispatcher {
    /// Refuses to start when an irreversible action has no autonomy rule. Builds the context only
    /// after the check passes.
    pub fn start(
        actions: &'static [ActionSpec],
        ctx: impl FnOnce() -> Ctx,
    ) -> Result<Self, NoAutonomyRule> {
        check_autonomy_rules(actions)?;
        Ok(Self {
            actions,
            ctx: ctx(),
        })
    }

    /// Runs the action called `name` on `input`, as the user.
    pub async fn dispatch(&self, name: &str, input: Value) -> Result<Value, CoreError> {
        call(self.actions, self.ctx.clone(), name, input).await
    }

    /// A receiver of every event the core sends from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.ctx.events.subscribe()
    }

    /// The newest picture of the live page on screen, or `None` while the window shows none.
    pub fn frames(&self) -> watch::Receiver<Option<Frame>> {
        self.ctx.live.frames()
    }
}

fn panicked(action: &str, payload: &(dyn Any + Send)) -> String {
    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
    match message {
        Some(message) => format!("{action} panicked: {message}"),
        None => format!("{action} panicked"),
    }
}

/// Wraps a typed action as an [`ActionSpec::call`], or the typed work of a kind as its run: JSON in,
/// JSON out.
pub fn json_call<C, I, O, F>(
    ctx: C,
    input: Value,
    action: fn(C, I) -> F,
) -> BoxFuture<Result<Value, CoreError>>
where
    C: Send + 'static,
    I: DeserializeOwned + 'static,
    O: Serialize,
    F: Future<Output = Result<O, CoreError>> + Send + 'static,
{
    Box::pin(async move {
        let kind = match input {
            Value::Object(_) => None,
            Value::String(_) => Some("a string"),
            Value::Number(_) => Some("a number"),
            Value::Bool(_) => Some("a boolean"),
            Value::Null => Some("null"),
            Value::Array(_) => Some("an array"),
        };
        if let Some(kind) = kind {
            return Err(CoreError::new(
                ErrorCode::InvalidInput,
                format!("the input must be a JSON object, not {kind}"),
            ));
        }
        let input = serde_json::from_value(input)
            .map_err(|error| CoreError::new(ErrorCode::InvalidInput, error.to_string()))?;
        let output = action(ctx, input).await?;
        serde_json::to_value(output)
            .map_err(|error| CoreError::new(ErrorCode::InvalidOutput, error.to_string()))
    })
}

/// The JSON Schema of `T` as an input, which may leave out a field that can be empty.
#[cfg(feature = "schema")]
pub fn schema<T: JsonSchema>() -> Schema {
    schema_for!(T)
}

/// The JSON Schema of `T` as the core sends it, with every field there and null in an empty one.
#[cfg(feature = "schema")]
pub fn output_schema<T: JsonSchema>() -> Schema {
    SchemaSettings::default()
        .for_serialize()
        .into_generator()
        .into_root_schema_for::<T>()
}
