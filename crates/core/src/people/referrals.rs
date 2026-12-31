//! What the Referrals screen shows, and what the candidate can do on it
//! (`coding-agent/specs/ui.md`, section 4.7).

use std::collections::HashMap;

use findsyoujobs_store::applications::{self as rows, Stage};
use findsyoujobs_store::ops::Subject;
use findsyoujobs_store::people::{
    self as store, Answer, Ask, AskKind, AskState, Company, Employer, Person, Referral, Role,
};
use findsyoujobs_store::{Connection, StoreError};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::plan::{self, Desk, WaitEnd};
use super::{
    FIND, PeopleAccount, account_of, ask_once, changed, connected, desk, employer, open_site, site,
};
use crate::app::{NoInput, NoOutput};
use crate::applications::{Application, ApplicationInput};
use crate::dispatch::Ctx;
use crate::documents;
use crate::error::{CoreError, ErrorCode};
use crate::jobs::JobInput;
use crate::settings::known;

/// Everybody the app found and every ask. A time is in milliseconds since 1970, UTC.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Referrals {
    pub account: PeopleAccount,
    /// The applications that wait or waited for a referral: those that wait first, then the best-scored
    /// job first.
    pub jobs: Vec<JobReferral>,
}

/// The people for 1 application.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct JobReferral {
    pub application_id: String,
    pub job_id: String,
    pub title: String,
    pub company: String,
    pub location: String,
    #[cfg_attr(feature = "schema", schemars(range(max = 100)))]
    pub score: Option<u8>,
    pub stage: Stage,
    /// When the application goes out, or null when it waits no more.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub applies_at: Option<i64>,
    /// Why it goes out then.
    pub applies_because: Option<WaitEnd>,
    /// When the wait ended, or null while it goes on.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub ended_at: Option<i64>,
    /// Whether the app looks for people now.
    pub is_searching: bool,
    /// Whether it has looked at all.
    pub is_searched: bool,
    /// The companies on the site that the employer can be, while the candidate has to say which. The app
    /// looks for nobody until then.
    pub companies: Vec<Company>,
    /// The people the app asks come first, in the order it picked them.
    pub people: Vec<ReferralPerson>,
}

/// Where a person stands, from the ask to the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "schema",
    derive(JsonSchema),
    schemars(rename = "PersonStanding")
)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// Nobody asked them.
    Found,
    Queued,
    /// The ask waits for the site.
    Paused,
    /// The app is past the click, and looks for it on the site.
    Checking,
    InviteSent,
    MessageSent,
    /// The application went on, and no answer came.
    NoReply,
    Accepted,
    /// They wrote, and the candidate has to write back.
    Replied,
    Referred,
    Declined,
    /// The app cannot tell whether the ask went out.
    NotConfirmed,
}

/// Why nothing goes to a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum NotAsked {
    /// The candidate said never to ask them.
    Never,
    /// The candidate stopped the ask.
    Stopped,
    /// The candidate had invited them before the app found them.
    AlreadyInvited,
    /// The site wants their email address with an invite.
    AsksForEmail,
    /// The site offers no invite to them.
    NoInvite,
    AlreadyConnected,
    /// The site takes no message to them.
    NotConnected,
    /// A message of the candidate's own waits in the box.
    DraftInTheWay,
    /// It never showed on the site.
    NotThere,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ReferralPerson {
    pub contact_id: String,
    pub name: String,
    /// The address of their page on the site.
    pub url: String,
    pub headline: String,
    pub location: String,
    /// 1, 2 or 3 steps from the candidate, or null when the site does not say.
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 3)))]
    pub degree: Option<u8>,
    pub role: Role,
    /// When the app found them for this application.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub found_at: i64,
    pub standing: Standing,
    /// When they came to it.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub since: i64,
    /// Why nothing goes to them, or null when something did or when their turn may come.
    pub not_asked: Option<NotAsked>,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub accepted_at: Option<i64>,
    pub is_archived: bool,
    /// Whether the candidate said never to ask them, also after an ask.
    pub is_never: bool,
    /// What went to them or will, the oldest first.
    pub asks: Vec<SentAsk>,
    /// The oldest first.
    pub replies: Vec<TheirReply>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct SentAsk {
    pub id: String,
    pub kind: AskKind,
    /// The exact words. An invite with no note has none.
    pub text: String,
    pub state: AskState,
    /// About when it goes out, or null when it went or the app can't tell.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub goes_at: Option<i64>,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub sent_at: Option<i64>,
    /// When the app read on the site how it ended.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub settled_at: Option<i64>,
    /// How many notes the account has for the month, when this invite takes the last one or finds none left.
    pub spent_notes: Option<u32>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct TheirReply {
    /// Its first line.
    pub quote: String,
    /// What it says to the ask, or null until a model has read it.
    pub answer: Option<Answer>,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub read_at: i64,
}

/// The input of `referrals.resolve_company`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CompanyInput {
    /// The application whose employer it is.
    pub id: String,
    /// The handle of 1 of the job's `companies`, or none when the employer is none of them.
    pub handle: Option<String>,
}

/// The input of `asks.stop`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AskInput {
    pub id: String,
}

/// The input of `contacts.never_ask`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ContactInput {
    pub id: String,
}

fn standing(desk: &Desk, person: &Person, referral: &Referral) -> (Standing, i64) {
    let contact = &person.contact_id;
    if let Some(reply) = desk.replies_of(contact).next_back() {
        let standing = match reply.answer {
            Some(Answer::Yes) => Standing::Referred,
            Some(Answer::No) => Standing::Declined,
            Some(Answer::Other) | None => Standing::Replied,
        };
        return (standing, reply.read_at);
    }
    let alive = |ask: &&Ask| !matches!(ask.state, AskState::NotSent | AskState::Cancelled);
    let Some(ask) = desk.asks_to(contact).filter(alive).last() else {
        return (Standing::Found, person.found_at);
    };
    let sent_at = ask.sent_at.unwrap_or(ask.created_at);
    let standing = match ask.state {
        AskState::Queued if ask.kind == AskKind::Message && person.accepted_at.is_some() => {
            let accepted_at = person.accepted_at.unwrap_or(ask.created_at);
            return (Standing::Accepted, accepted_at);
        }
        AskState::Queued if !desk.is_site_open() || !desk.asks_people() => Standing::Paused,
        AskState::Queued => return (Standing::Queued, ask.created_at),
        AskState::Sending => Standing::Checking,
        AskState::Unconfirmed => Standing::NotConfirmed,
        _ => match (ask.kind, person.accepted_at) {
            (AskKind::Invite, Some(accepted_at)) => return (Standing::Accepted, accepted_at),
            _ if referral.ended_at.is_some_and(|ended| ended > sent_at) => Standing::NoReply,
            (AskKind::Invite, None) => Standing::InviteSent,
            (AskKind::Message, _) => Standing::MessageSent,
        },
    };
    (standing, sent_at)
}

/// What the queued asks do if nothing changes.
#[derive(Default)]
struct Ahead {
    /// When each one goes out.
    goes: HashMap<String, i64>,
    /// The one that takes the last note of the month, and how many notes the month has.
    last_note: Option<(String, u32)>,
}

impl Ahead {
    fn takes_last_note(&self, ask: &Ask) -> Option<u32> {
        let last = self.last_note.as_ref().filter(|(id, _)| *id == ask.id);
        last.map(|(_, most)| *most)
    }
}

fn seen(
    desk: &Desk,
    person: &Person,
    referral: &Referral,
    ahead: &Ahead,
    origin: &str,
) -> Result<ReferralPerson, CoreError> {
    let (standing, since) = standing(desk, person, referral);
    let contact = &person.contact_id;
    let asks = desk.asks_to(contact).map(|ask| SentAsk {
        id: ask.id.clone(),
        kind: ask.kind,
        text: ask.text.clone(),
        state: ask.state,
        goes_at: ahead.goes.get(&ask.id).copied(),
        sent_at: ask.sent_at,
        settled_at: ask.settled_at,
        spent_notes: ahead.takes_last_note(ask).or(ask.spent_notes),
    });
    let replies = desk.replies_of(contact).map(|reply| TheirReply {
        quote: reply.quote.clone(),
        answer: reply.answer,
        read_at: reply.read_at,
    });
    let refused = match desk.asks_to(contact).last() {
        Some(ask) if ask.state == AskState::Cancelled => Some(NotAsked::Stopped),
        Some(ask) if ask.state == AskState::NotSent => {
            let why = ask.why.as_deref();
            why.map(|why| known("why", why)).transpose()?
        }
        _ => None,
    };
    let never = person.never_at.map(|_| NotAsked::Never);
    let invited = person.is_invited.then_some(NotAsked::AlreadyInvited);
    Ok(ReferralPerson {
        contact_id: contact.clone(),
        name: person.name.clone(),
        url: format!("{origin}/in/{}/", person.handle),
        headline: person.headline.clone(),
        location: person.place.clone(),
        degree: person.degree,
        role: person.role,
        found_at: person.found_at,
        standing,
        since,
        not_asked: never
            .or(refused)
            .or(invited)
            .filter(|_| standing == Standing::Found),
        accepted_at: person.accepted_at,
        is_archived: person.archived_at.is_some(),
        is_never: person.never_at.is_some(),
        asks: asks.collect(),
        replies: replies.collect(),
    })
}

pub async fn list(ctx: Ctx, _input: NoInput) -> Result<Referrals, CoreError> {
    let mut desk = desk(&ctx).await?;
    let account = account_of(&ctx, &desk).await?;
    let now = ctx.clock.now();
    let origin = ctx.people.as_ref().map(|module| module.origin.clone());
    let origin = origin.unwrap_or_default();
    let ahead = if ctx.people.is_some() && desk.is_site_open() {
        let budgets = site::budgets(&ctx).await?;
        let goes = desk.forecast(&budgets, now);
        let last_note = desk.last_note(&budgets, &goes, now);
        Ahead { goes, last_note }
    } else {
        Ahead::default()
    };
    let mut jobs = Vec::new();
    for referral in &desk.referrals {
        let id = &referral.application_id;
        let applies = plan::waits(referral).then(|| desk.expects(referral, &ahead.goes, now));
        let people = desk.people_of(id);
        let mut people: Vec<_> = people
            .map(|person| seen(&desk, person, referral, &ahead, &origin))
            .collect::<Result<_, _>>()?;
        people.sort_by_key(|person| {
            let is_found = person.standing == Standing::Found;
            (is_found, person.degree.unwrap_or(4), person.role)
        });
        jobs.push(JobReferral {
            application_id: id.clone(),
            job_id: referral.job_id.clone(),
            title: referral.title.clone(),
            company: referral.company.clone(),
            location: referral.place.clone(),
            score: referral.score,
            stage: referral.stage,
            applies_at: applies.map(|(at, _)| at.max(now)),
            applies_because: applies.map(|(_, because)| because),
            ended_at: referral.ended_at,
            is_searching: desk.is_searching(id),
            is_searched: referral.searched_at.is_some(),
            companies: desk.asks_which(referral).to_vec(),
            people,
        });
    }
    jobs.sort_by_key(|job| job.applies_at.is_none());
    Ok(Referrals { account, jobs })
}

/// Starts an application that waits for a referral: it queues the resume, finds people at the company,
/// asks them, and sends the application after the wait.
pub async fn start(ctx: Ctx, input: JobInput) -> Result<Application, CoreError> {
    let account = connected(&ctx).await?;
    if !account.asks_first {
        let detail = "the candidate asks nobody for a referral";
        return Err(CoreError::new(ErrorCode::PeopleOff, detail));
    }
    let application = documents::apply(ctx.clone(), input).await?;
    let (id, by, now) = (
        application.card.id,
        ctx.caller.requested_by(),
        ctx.clock.now(),
    );
    let of = id.clone();
    let wait = move |db: &Connection| {
        let Some((application, _)) = rows::get(db, &of)? else {
            return Ok(false);
        };
        let can_wait = matches!(application.stage, Stage::Queued | Stage::SeekingReferral);
        if application.is_sent || !can_wait {
            return Ok(false);
        }
        rows::change_stage(db, &of, Stage::SeekingReferral, by, now)?;
        store::want(db, &of, now)?;
        Ok(true)
    };
    if !ctx.store.write(wait).await? {
        let detail = "the application is past the wait for a referral";
        return Err(CoreError::new(ErrorCode::AlreadySent, detail));
    }
    changed(&ctx);
    crate::applications::get(ctx, ApplicationInput { id }).await
}

/// Looks for 10 more people for 1 application. An employer that was none of the listed companies is looked up
/// again.
pub async fn discover(ctx: Ctx, input: ApplicationInput) -> Result<NoOutput, CoreError> {
    open_site(&ctx).await?;
    let id = input.id.clone();
    let look_again = move |db: &Connection| {
        let employer = employer_of(db, &id)?;
        if let Some((key, Some(known))) = &employer
            && known.picked_at.is_some()
            && known.handle.is_none()
        {
            store::forget_employer(db, key)?;
        }
        Ok(employer.is_some())
    };
    let id = input.id;
    if !ctx.store.write(look_again).await? {
        return Err(CoreError::new(ErrorCode::UnknownApplication, id));
    }
    let subject = Subject {
        application_id: Some(id.clone()),
        ..Subject::default()
    };
    ask_once(&ctx, FIND, subject, json!({ "id": id })).await?;
    changed(&ctx);
    Ok(NoOutput {})
}

/// The key of an application's employer, and what the app knows of it. `None` says that the application asks
/// nobody.
fn employer_of(
    db: &Connection,
    application: &str,
) -> Result<Option<(String, Option<Employer>)>, StoreError> {
    let mut referrals = store::referrals(db)?.into_iter();
    let Some(referral) = referrals.find(|one| one.application_id == application) else {
        return Ok(None);
    };
    let key = employer::key(&referral);
    let known = store::employers(db)?.into_iter().find(|one| one.key == key);
    Ok(Some((key, known)))
}

/// Keeps which company on the site an employer is, for this job and every later one. The search for people
/// starts by itself.
pub async fn resolve_company(ctx: Ctx, input: CompanyInput) -> Result<NoOutput, CoreError> {
    let CompanyInput { id, handle } = input;
    let now = ctx.clock.now();
    let of = id.clone();
    let keep = move |db: &Connection| {
        let Some((_, known)) = employer_of(db, &of)? else {
            return Ok(Err((ErrorCode::UnknownApplication, of)));
        };
        let open = known.filter(|one| one.picked_at.is_none());
        let is_offered = |one: &Employer| {
            let mut offered = one.companies.iter().map(|company| &company.handle);
            handle
                .as_ref()
                .is_none_or(|handle| offered.any(|one| one == handle))
        };
        let Some(employer) = open.filter(is_offered) else {
            let detail = "the app asked for no such company".to_owned();
            return Ok(Err((ErrorCode::InvalidInput, detail)));
        };
        store::set_employer(
            db,
            &Employer {
                handle,
                picked_at: Some(now),
                ..employer
            },
        )?;
        Ok(Ok(()))
    };
    let kept = ctx.store.write(keep).await?;
    kept.map_err(|(code, detail)| CoreError::new(code, detail))?;
    changed(&ctx);
    Ok(NoOutput {})
}

/// Stops an ask before it goes out.
pub async fn stop_ask(ctx: Ctx, input: AskInput) -> Result<NoOutput, CoreError> {
    let (id, now) = (input.id, ctx.clock.now());
    let stop = move |db: &Connection| -> Result<bool, StoreError> { store::stop(db, &id, now) };
    if !ctx.store.write(stop).await? {
        let detail = "it went out, or may have";
        return Err(CoreError::new(ErrorCode::AskIsOut, detail));
    }
    changed(&ctx);
    Ok(NoOutput {})
}

/// Keeps that the candidate wants nothing sent to a person, and stops what was queued for them.
pub async fn never_ask(ctx: Ctx, input: ContactInput) -> Result<NoOutput, CoreError> {
    let (id, now) = (input.id, ctx.clock.now());
    let never = move |db: &Connection| store::never_ask(db, &id, now);
    ctx.store.write(never).await?;
    changed(&ctx);
    Ok(NoOutput {})
}
