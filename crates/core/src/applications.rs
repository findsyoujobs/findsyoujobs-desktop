use std::mem;
use std::sync::{Arc, Mutex, PoisonError};

use findsyoujobs_sources::canonical::canonical_url;
use findsyoujobs_sources::identity::{content_hash, fingerprint, role_key};
use findsyoujobs_sources::words::words;
use findsyoujobs_store::applications::{
    self, Application as Row, Event, EventKind, Logged, Origin, Stage,
};
use findsyoujobs_store::apply::{self, Run, Source, Status};
use findsyoujobs_store::jobs::ManualJob;
use findsyoujobs_store::mail::{self, Kind};
use findsyoujobs_store::ops::{RequestedBy, State};
use findsyoujobs_store::people::{self, Answer, Heard};
use findsyoujobs_store::{Connection, DueAt, StoreError, holds};
use futures_util::future::try_join_all;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::broadcast;
use tokio::task::AbortHandle;

use crate::app::{NoInput, NoOutput};
use crate::apply::{KIND as FORM, RunWants};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::event::Event as CoreEvent;
use crate::llm::holds::Hold;
use crate::mail::MailSignal;
use crate::settings::known as known_name;

/// The output of `applications.list`: every application, the one that changed its stage last first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Applications {
    pub applications: Vec<ApplicationCard>,
}

/// The wait for the next row that settles by itself. Each new list begins it again, because each change of a
/// row moves that time.
#[derive(Default)]
pub struct Settling(Mutex<Option<AbortHandle>>);

impl Settling {
    fn at(&self, ctx: &Ctx, next: Option<DueAt>) {
        let wait = next.map(|due| {
            let (clock, events) = (Arc::clone(&ctx.clock), ctx.events.clone());
            let settles = async move {
                clock.until(due).await;
                tell(&events);
            };
            tokio::spawn(settles).abort_handle()
        });
        let mut waits = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(before) = std::mem::replace(&mut *waits, wait) {
            before.abort();
        }
    }
}

/// Tells the window that a row stands in another place.
pub(crate) fn changed(ctx: &Ctx) {
    tell(&ctx.events);
}

fn tell(events: &broadcast::Sender<CoreEvent>) {
    if let Err(error) = events.send(CoreEvent::ApplicationsChanged) {
        eprintln!("no window heard that the applications changed: {error}");
    }
}

/// 1 application on the board. The title and the company are its job's. A time is in milliseconds
/// since 1970, UTC.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ApplicationCard {
    pub id: String,
    pub job_id: String,
    pub title: String,
    pub company: String,
    pub stage: Stage,
    pub origin: Origin,
    /// When it was sent, or null when the app does not know.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub applied_at: Option<i64>,
    /// When it came to its stage.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub stage_since: i64,
    /// How well its job fits the candidate, from 0 to 100.
    #[cfg_attr(feature = "schema", schemars(range(max = 100)))]
    pub score: Option<u8>,
    /// Whether the employer has it, or may have it. The app never removes such a one.
    pub is_sent: bool,
    /// Whether the candidate put it away.
    pub is_archived: bool,
    /// Whether it waits for the candidate: for an answer, a finish by hand, a word on what was sent, a
    /// resume, or a look at a mail to answer.
    pub needs_user: bool,
    /// Whether nothing is expected of it: nothing changed about it since the candidate marked it as
    /// settled, or for 7 days in which it did not need them. A later change makes it false again.
    pub is_settled: bool,
    /// Where its tailored resume stands, or null when nobody asked for one.
    pub resume: Option<ResumeState>,
    /// Where its form stands and what that needs, or null when the form needs nothing.
    pub form: Option<FormState>,
    /// What its run waits for the candidate to do on the open page of its form, or null when it waits for
    /// nothing from them.
    pub run_wants: Option<RunWants>,
    /// What stops the model calls for its form or its resume now, or null when nothing does.
    pub waits_for: Option<Hold>,
    /// How many questions its form waits for.
    pub open_questions: u32,
    /// What the newest mail says that is about this application and no other.
    pub news: Option<ApplicationNews>,
    /// Whether a mail came that the candidate did not see yet.
    pub has_new_mail: bool,
    /// What the newest such mail wants that the candidate must answer: an interview, a test or an offer.
    pub mail_to_answer: Option<Kind>,
}

/// What a mail said of an application.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ApplicationNews {
    pub kind: Kind,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub received_at: i64,
    /// The last day of a coding test or another task, as YYYY-MM-DD.
    pub due_on: Option<String>,
}

/// Where the tailored resume of an application stands.
#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ResumeState {
    Writing,
    Ready,
    /// The candidate changed their own resume after the app wrote this one, and nothing is sent yet.
    OutOfDate,
    /// The writing failed or was stopped, and there is none.
    NotWritten,
}

impl ResumeState {
    pub(crate) fn of(row: &Row) -> Option<Self> {
        match row.tailoring {
            Some(State::Queued | State::Running | State::Waiting) => Some(Self::Writing),
            _ if row.is_resume_old && !row.is_sent => Some(Self::OutOfDate),
            _ if row.has_resume => Some(Self::Ready),
            Some(_) => Some(Self::NotWritten),
            None => None,
        }
    }
}

/// Where the form of an application stands that is not sent yet. Each name but `filling`, `stopped` and
/// `tested` waits for the candidate.
#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FormState {
    /// The app fills it, or is about to.
    Filling,
    /// It asked what only the candidate can answer.
    Questions,
    /// The candidate answered every question of it, and it is not sent yet.
    Answered,
    Captcha,
    /// The page wants a code that it sent by mail.
    EmailCode,
    /// The page wants an account.
    Account,
    /// The page wants a file that the app does not have.
    File,
    /// The posting closed before the form went out.
    Closed,
    /// The app sent it and cannot tell whether it arrived.
    Unconfirmed,
    NotSent,
    /// The candidate stopped it.
    Stopped,
    /// A test run ended before Submit.
    Tested,
}

impl FormState {
    fn of(row: &Row) -> Result<Option<Self>, CoreError> {
        if !matches!(row.stage, Stage::Queued | Stage::SeekingReferral) {
            return Ok(None);
        }
        if row.is_applying {
            return Ok(Some(Self::Filling));
        }
        if row.is_closed && !row.is_sent {
            return Ok(Some(Self::Closed));
        }
        let Some(last) = &row.last_run else {
            return Ok(None);
        };
        let code = last.code.as_deref();
        let code = code.map(|code| known_name("code", code)).transpose()?;
        Ok(match last.status {
            Status::Filling | Status::Submitting => Some(Self::Filling),
            Status::Unconfirmed => Some(Self::Unconfirmed),
            _ if row.is_sent => None,
            Status::Submitted | Status::AlreadyApplied => None,
            Status::WaitingForUser if last.open_questions > 0 => Some(Self::Questions),
            Status::WaitingForUser if last.has_asked => Some(Self::Answered),
            Status::WaitingForUser => Some(Self::NotSent),
            Status::Cancelled => Some(Self::Stopped),
            Status::Blocked | Status::Failed | Status::NotSubmitted | Status::Interrupted => {
                Some(match code {
                    Some(ErrorCode::CaptchaShown) => Self::Captcha,
                    Some(ErrorCode::EmailCodeNeeded) => Self::EmailCode,
                    Some(ErrorCode::AccountNeeded) => Self::Account,
                    Some(ErrorCode::FileNeeded) => Self::File,
                    Some(ErrorCode::PostingClosed) => Self::Closed,
                    Some(ErrorCode::StoppedBeforeSubmit) => Self::Tested,
                    _ => Self::NotSent,
                })
            }
        })
    }
}

/// A whole application, with its history, the newest event first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Application {
    pub card: ApplicationCard,
    /// The link to its posting.
    pub url: Option<String>,
    pub location: String,
    pub notes: String,
    pub history: Vec<ApplicationEvent>,
    /// The mails beside it, the newest first.
    pub mails: Vec<MailSignal>,
}

/// 1 change in an application's history. A change of the notes names no stage.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ApplicationEvent {
    pub kind: EventKind,
    pub from_stage: Option<Stage>,
    pub to_stage: Option<Stage>,
    pub made_by: RequestedBy,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub at: i64,
    /// The mail that made the app write it, or null.
    pub mail: Option<CausingMail>,
    /// How the try ended, of a `form_tried`.
    pub form: Option<TriedForm>,
    /// Who wrote back and what, of a `person_replied`.
    pub reply: Option<HeardReply>,
    /// What the form asked and got, of a `referral_answered`.
    pub answer: Option<ReferralAnswer>,
}

/// What a form that went out said of who referred the candidate.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ReferralAnswer {
    pub question: String,
    pub answer: String,
}

/// What a person whom the app asked for a referral wrote back.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct HeardReply {
    pub name: String,
    /// The first line of the reply.
    pub quote: String,
    pub answer: Answer,
}

/// How 1 try to send a form ended.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct TriedForm {
    pub status: Status,
    pub code: Option<ErrorCode>,
    /// The page's own words for it.
    pub evidence: String,
}

/// The mail behind a change.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct CausingMail {
    pub sender: String,
    pub sender_name: String,
    pub subject: String,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub received_at: i64,
}

/// The input of `applications.add_manual`: an application the candidate sent outside the app. It
/// needs a link to the posting or the posting's text.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LogApplication {
    pub title: String,
    pub company: String,
    /// `applied` or a later stage.
    pub stage: Stage,
    /// When it was sent, in milliseconds since 1970, UTC.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub applied_at: i64,
    pub url: Option<String>,
    /// The posting's text.
    pub text: Option<String>,
    pub notes: Option<String>,
}

/// The application that an action is about.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ApplicationInput {
    pub id: String,
}

/// The input of `applications.move`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MoveApplication {
    pub id: String,
    pub stage: Stage,
}

/// The input of `applications.set_settled`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SettleApplication {
    pub id: String,
    pub is_settled: bool,
}

/// The input of `applications.update`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ApplicationNotes {
    pub id: String,
    pub notes: String,
}

/// What the filling of its form or the writing of its resume waits for.
fn hold_of(db: &Connection, row: &Row) -> Result<Option<holds::Hold>, StoreError> {
    let waiting = row.waiting.as_ref();
    waiting.map_or(Ok(None), |operation| holds::of(db, operation))
}

/// Whether an application waits for the candidate. The sidebar's group Needs you is this rule.
fn needs_user(
    row: &Row,
    resume: Option<ResumeState>,
    form: Option<FormState>,
    hold: Option<&Hold>,
    run_wants: Option<RunWants>,
) -> bool {
    if row.is_archived || row.stage == Stage::Rejected {
        return false;
    }
    let is_unsent = !row.is_sent && matches!(row.stage, Stage::Queued | Stage::SeekingReferral);
    let waits_for_resume = is_unsent
        && matches!(
            form,
            None | Some(FormState::NotSent | FormState::Stopped | FormState::Tested)
        );
    let needs_work = match (resume, form) {
        (Some(ResumeState::Writing), _) if waits_for_resume => false,
        (Some(ResumeState::NotWritten), _) if waits_for_resume => true,
        (_, None) => false,
        (_, Some(form)) => !matches!(
            form,
            FormState::Filling | FormState::Stopped | FormState::Tested
        ),
    };
    needs_work
        || run_wants.is_some()
        || hold.is_some_and(|hold| hold.needs_user)
        || row.mail_to_answer.is_some()
}

impl ApplicationCard {
    fn at(
        now: i64,
        row: Row,
        hold: Option<holds::Hold>,
        run_wants: Option<RunWants>,
    ) -> Result<Self, CoreError> {
        let (resume, form) = (ResumeState::of(&row), FormState::of(&row)?);
        let waits_for = hold.map(Hold::of).transpose()?;
        let needs_user = needs_user(&row, resume, form, waits_for.as_ref(), run_wants);
        Ok(Self {
            needs_user,
            run_wants,
            is_settled: row.is_settled(now, needs_user),
            resume,
            form,
            waits_for,
            open_questions: row.last_run.as_ref().map_or(0, |last| last.open_questions),
            score: row.score,
            id: row.id,
            job_id: row.job_id,
            title: row.title,
            company: row.company,
            stage: row.stage,
            origin: row.origin,
            applied_at: row.applied_at,
            is_sent: row.is_sent,
            is_archived: row.is_archived,
            stage_since: row.stage_since,
            news: row.news.map(|news| ApplicationNews {
                kind: news.kind,
                received_at: news.received_at,
                due_on: news.due_on,
            }),
            has_new_mail: row.has_new_mail,
            mail_to_answer: row.mail_to_answer,
        })
    }
}

pub(crate) struct Found {
    now: i64,
    row: Row,
    hold: Option<holds::Hold>,
    events: Vec<Event>,
    runs: Vec<Run>,
    replies: Vec<Heard>,
    sent: Option<(i64, Vec<apply::Answer>)>,
    mails: Vec<mail::Mail>,
}

pub(crate) fn find(db: &Connection, id: &str, now: i64) -> Result<Option<Found>, StoreError> {
    let Some((row, events)) = applications::get(db, id)? else {
        return Ok(None);
    };
    let runs = apply::of_application(db, id)?;
    let mut sent = runs.iter().filter_map(|run| {
        let went_out = matches!(run.status, Status::Submitted | Status::Unconfirmed);
        Some((&run.id, run.submitted_at.filter(|_| went_out)?))
    });
    let sent = match sent.next() {
        Some((run, at)) => Some((at, apply::answers(db, run)?)),
        None => None,
    };
    Ok(Some(Found {
        now,
        hold: hold_of(db, &row)?,
        row,
        events,
        sent,
        runs,
        replies: people::heard(db, id)?,
        mails: mail::of(db, id)?,
    }))
}

impl From<Event> for ApplicationEvent {
    fn from(event: Event) -> Self {
        Self {
            kind: event.kind,
            from_stage: event.from_stage,
            to_stage: event.to_stage,
            made_by: event.made_by,
            at: event.created_at,
            mail: event.mail.map(|mail| CausingMail {
                sender: mail.sender,
                sender_name: mail.sender_name,
                subject: mail.subject,
                received_at: mail.received_at,
            }),
            form: None,
            reply: None,
            answer: None,
        }
    }
}

impl From<Heard> for ApplicationEvent {
    fn from(heard: Heard) -> Self {
        Self {
            kind: EventKind::PersonReplied,
            from_stage: None,
            to_stage: None,
            made_by: RequestedBy::App,
            at: heard.read_at,
            mail: None,
            form: None,
            reply: Some(HeardReply {
                name: heard.name,
                quote: heard.quote,
                answer: heard.answer,
            }),
            answer: None,
        }
    }
}

fn tried(run: Run) -> Result<Option<ApplicationEvent>, CoreError> {
    let Some(at) = run.ended_at else {
        return Ok(None);
    };
    let code = run.code.as_deref();
    Ok(Some(ApplicationEvent {
        kind: EventKind::FormTried,
        from_stage: None,
        to_stage: None,
        made_by: RequestedBy::App,
        at,
        mail: None,
        form: Some(TriedForm {
            status: run.status,
            code: code.map(|code| known_name("code", code)).transpose()?,
            evidence: run.evidence,
        }),
        reply: None,
        answer: None,
    }))
}

fn answered(sent: Option<(i64, Vec<apply::Answer>)>) -> Vec<ApplicationEvent> {
    let (at, answers) = sent.unwrap_or_default();
    let answers = answers.into_iter().rev();
    let answers = answers.filter(|one| one.source == Source::Referral);
    let events = answers.map(|one| ApplicationEvent {
        kind: EventKind::ReferralAnswered,
        from_stage: None,
        to_stage: None,
        made_by: RequestedBy::App,
        at,
        mail: None,
        form: None,
        reply: None,
        answer: Some(ReferralAnswer {
            question: one.label,
            answer: one.answer,
        }),
    });
    events.collect()
}

fn woven(events: Vec<ApplicationEvent>, others: Vec<ApplicationEvent>) -> Vec<ApplicationEvent> {
    let mut others = others.into_iter().peekable();
    let mut woven = Vec::new();
    for event in events {
        let is_change = event.kind == EventKind::StageChange;
        let is_above =
            |one: &ApplicationEvent| one.at > event.at || (one.at == event.at && !is_change);
        while let Some(one) = others.next_if(is_above) {
            woven.push(one);
        }
        woven.push(event);
    }
    woven.extend(others);
    woven
}

impl Found {
    /// The application, and what its run waits for now.
    pub(crate) fn told(self, ctx: &Ctx) -> Result<Application, CoreError> {
        let mut row = self.row;
        let wants = ctx.waits.of(&row.id);
        let events = self.events.into_iter().map(ApplicationEvent::from);
        let tries = self.runs.into_iter().map(tried);
        let tries: Vec<_> = tries.collect::<Result<_, _>>()?;
        let replies = self.replies.into_iter().map(ApplicationEvent::from);
        let mails = self.mails.into_iter().map(MailSignal::try_from);
        let history = woven(events.collect(), tries.into_iter().flatten().collect());
        Ok(Application {
            mails: mails.collect::<Result<_, _>>()?,
            url: row.url.take(),
            location: std::mem::take(&mut row.location),
            notes: std::mem::take(&mut row.notes),
            card: ApplicationCard::at(self.now, row, self.hold, wants)?,
            history: woven(woven(history, answered(self.sent)), replies.collect()),
        })
    }
}

pub async fn list(ctx: Ctx, _input: NoInput) -> Result<Applications, CoreError> {
    let read = |db: &_| {
        let rows = applications::list(db)?.into_iter();
        rows.map(|row| Ok((hold_of(db, &row)?, row))).collect()
    };
    let rows: Vec<_> = ctx.store.read(read).await?;
    let now = ctx.clock.now();
    let mut next = None;
    let card = |(hold, row): (_, Row)| {
        let settles = row.settles_at(now);
        let wants = ctx.waits.of(&row.id);
        let card = ApplicationCard::at(now, row, hold, wants)?;
        if !card.needs_user && !card.is_settled {
            next = [next, settles]
                .into_iter()
                .flatten()
                .min_by_key(|due: &DueAt| due.at_ms());
        }
        Ok(card)
    };
    let applications = rows
        .into_iter()
        .map(card)
        .collect::<Result<_, CoreError>>()?;
    ctx.settling.at(&ctx, next);
    Ok(Applications { applications })
}

pub async fn get(ctx: Ctx, input: ApplicationInput) -> Result<Application, CoreError> {
    let (id, now) = (input.id.clone(), ctx.clock.now());
    let found = ctx.store.read(move |db| find(db, &id, now)).await?;
    known(&ctx, found, input.id)
}

pub async fn add_manual(ctx: Ctx, input: LogApplication) -> Result<Application, CoreError> {
    let now = ctx.clock.now();
    let logged = logged(input, now)?;
    let title = logged.job.title.clone();
    let added = ctx.store.write(move |db| {
        applications::log(db, &logged, now)?.map_or(Ok(None), |id| find(db, &id, now))
    });
    added
        .await?
        .ok_or_else(|| CoreError::new(ErrorCode::AlreadyTracked, title))?
        .told(&ctx)
}

pub async fn change_stage(ctx: Ctx, input: MoveApplication) -> Result<Application, CoreError> {
    let (id, by, now) = (input.id.clone(), ctx.caller.requested_by(), ctx.clock.now());
    let (to, ends) = (input.stage, Ends::at(input.stage));
    let moves = move |db: &_| {
        applications::change_stage(db, &id, to, by, now)?;
        find(db, &id, now)
    };
    let moved = ending(&ctx, &input.id, move |_| Ok(ends), moves).await?;
    known(&ctx, moved, input.id)
}

pub async fn update(ctx: Ctx, input: ApplicationNotes) -> Result<Application, CoreError> {
    let (id, by, now) = (input.id.clone(), ctx.caller.requested_by(), ctx.clock.now());
    let writes = move |db: &_| {
        applications::write_notes(db, &id, &input.notes, by, now)?;
        find(db, &id, now)
    };
    let written = ending(&ctx, &input.id, |_| Ok(Ends::Nothing), writes).await?;
    known(&ctx, written, input.id)
}

/// Takes an application off the board. Its job is back in Discover.
pub async fn remove(ctx: Ctx, input: ApplicationInput) -> Result<NoOutput, CoreError> {
    let (id, now) = (input.id.clone(), ctx.clock.now());
    let ends = |row: &Row| match row.is_sent {
        true => Err(ErrorCode::AlreadySent),
        false => Ok(Ends::All),
    };
    let removes = move |db: &_| applications::remove(db, &id, now);
    ending(&ctx, &input.id, ends, removes).await?;
    Ok(NoOutput {})
}

/// What ends of the work on an application.
#[derive(Clone, Copy)]
enum Ends {
    Nothing,
    Form,
    All,
}

impl Ends {
    /// From Applied on the employer has the application, so the app sends no form of it.
    fn at(stage: Stage) -> Self {
        match stage {
            Stage::Queued | Stage::SeekingReferral => Self::Nothing,
            Stage::Applied | Stage::Interviewing | Stage::Offer => Self::Form,
            Stage::Rejected => Self::All,
        }
    }

    fn has(self, kind: &str) -> bool {
        match self {
            Self::Nothing => false,
            Self::Form => kind == FORM,
            Self::All => true,
        }
    }
}

/// Stops the work on an application that `change` ends, and then makes the change, so that a busy store
/// keeps no paid call alive. Work that was queued meanwhile stops after the change. If `ends` refuses, no
/// work stops and nothing changes.
async fn ending<T: Send + 'static>(
    ctx: &Ctx,
    id: &str,
    ends: impl Fn(&Row) -> Result<Ends, ErrorCode> + Copy + Send + 'static,
    change: impl FnOnce(&Connection) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, CoreError> {
    let refused = |code| CoreError::new(code, id);
    let (before, after, leaving) = (id.to_owned(), id.to_owned(), ctx.clone());
    let going = ctx.store.read(move |db| work(db, &before, ends)).await?;
    stop(ctx, going.map_err(refused)?).await?;
    let changed = ctx.store.write(move |db| match work(db, &after, ends)? {
        Ok(queued_since) => {
            let seen = || seen(&leaving, db, &after);
            let changed = leaving.leaves.with(db, seen, || change(db))?;
            Ok(Ok((queued_since, changed)))
        }
        Err(code) => Ok(Err(code)),
    });
    let (queued_since, changed) = changed.await?.map_err(refused)?;
    stop(ctx, queued_since).await?;
    Ok(changed)
}

/// The operations of an application that end, or why they go on.
fn work(
    db: &Connection,
    id: &str,
    ends: impl Fn(&Row) -> Result<Ends, ErrorCode>,
) -> Result<Result<Vec<String>, ErrorCode>, StoreError> {
    let Some((row, _)) = applications::get(db, id)? else {
        return Ok(Err(ErrorCode::UnknownApplication));
    };
    let ends = match ends(&row) {
        Ok(ends) => ends,
        Err(code) => return Ok(Err(code)),
    };
    let going = applications::going(db, id)?.into_iter();
    let ended = going.filter(|(_, kind)| ends.has(kind));
    Ok(Ok(ended.map(|(operation, _)| operation).collect()))
}

async fn stop(ctx: &Ctx, operations: Vec<String>) -> Result<(), CoreError> {
    let stops = operations.iter().map(|id| ctx.runner.cancel(id));
    try_join_all(stops).await.map(drop)
}

/// Stops the work that ended when the mail `id` moved its application, if it moved 1.
pub(crate) async fn moved_by(ctx: &Ctx, id: String) -> Result<(), CoreError> {
    let ended = move |db: &_| {
        let moved =
            mail::get(db, &id)?.and_then(|mail| mail.moved_to.zip(mail.beside.into_iter().next()));
        let Some((to, application)) = moved else {
            return Ok(Vec::new());
        };
        let ended = work(db, &application.id, |_| Ok(Ends::at(to)))?;
        Ok(ended.unwrap_or_default())
    };
    stop(ctx, ctx.store.read(ended).await?).await
}

/// Puts an application away. It keeps its stage.
pub async fn archive(ctx: Ctx, input: ApplicationInput) -> Result<Application, CoreError> {
    let (id, now) = (input.id.clone(), ctx.clock.now());
    let archives = move |db: &_| {
        applications::archive(db, &id, now)?;
        find(db, &id, now)
    };
    let archived = ending(&ctx, &input.id, |_| Ok(Ends::All), archives).await?;
    known(&ctx, archived, input.id)
}

pub async fn set_settled(ctx: Ctx, input: SettleApplication) -> Result<Application, CoreError> {
    let (id, now) = (input.id.clone(), ctx.clock.now());
    let found = ctx.store.read(move |db| find(db, &id, now)).await?;
    let changed_at = found.as_ref().map_or(now, |found| found.row.changed_at);
    let needs_user = known(&ctx, found, input.id.clone())?.card.needs_user;
    let id = input.id.clone();
    let marks = move |db: &_| {
        let at = now.max(changed_at);
        applications::set_settled(db, &id, input.is_settled, needs_user, at)?;
        find(db, &id, now)
    };
    let marked = ending(&ctx, &input.id, |_| Ok(Ends::Nothing), marks).await?;
    known(&ctx, marked, input.id)
}

/// What a card of Casey's reads of an application.
pub(crate) fn seen(ctx: &Ctx, db: &Connection, id: &str) -> Result<Value, StoreError> {
    let found = find(db, id, ctx.clock.now())?;
    let told = found.map(|found| found.told(ctx)).transpose()?;
    Ok(json!(told))
}

pub(crate) fn known(ctx: &Ctx, found: Option<Found>, id: String) -> Result<Application, CoreError> {
    let found = found.ok_or_else(|| CoreError::new(ErrorCode::UnknownApplication, id))?;
    let mut application = found.told(ctx)?;
    let tries = application.history.iter_mut();
    for tried in tries.filter_map(|event| event.form.as_mut()) {
        tried.evidence = ctx.caller.page_words(mem::take(&mut tried.evidence));
    }
    Ok(application)
}

fn logged(input: LogApplication, now: i64) -> Result<Logged, CoreError> {
    let title = named("title", &input.title)?;
    let company = named("company", &input.company)?;
    if matches!(input.stage, Stage::Queued | Stage::SeekingReferral) {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            format!("an application that was sent can't be {}", input.stage),
        ));
    }
    if input.applied_at > now {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            "applied_at is in the future",
        ));
    }
    let description = input.text.unwrap_or_default().trim().to_owned();
    let url = match input.url.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(link) => Some(
            canonical_url(&with_scheme(link))
                .map_err(|error| CoreError::new(ErrorCode::NotAWebLink, error.to_string()))?,
        ),
    };
    let hash = if url.is_none() {
        Some(content_hash(&description).ok_or_else(|| {
            CoreError::new(
                ErrorCode::NoIdentity,
                "neither a link nor the posting's text",
            )
        })?)
    } else {
        None
    };
    Ok(Logged {
        job: ManualJob {
            canonical_url: url,
            content_hash: hash,
            fingerprint: fingerprint(&description),
            search_text: words(&format!("{title} {company}"), &[]).join(" "),
            role_key: role_key(&company, &title),
            title,
            company,
            description,
        },
        stage: input.stage,
        notes: input.notes.unwrap_or_default(),
        applied_at: input.applied_at,
    })
}

/// A link as people copy it out of a mail, such as `careers.tideline.example/jobs/42`.
fn with_scheme(link: &str) -> String {
    let host = link.split(['/', '?', '#']).next().unwrap_or_default();
    if host.contains('.') && !host.contains(':') {
        format!("https://{link}")
    } else {
        link.to_owned()
    }
}

fn named(field: &str, value: &str) -> Result<String, CoreError> {
    match value.trim() {
        "" => Err(CoreError::new(
            ErrorCode::InvalidInput,
            format!("the {field} is empty"),
        )),
        name => Ok(name.to_owned()),
    }
}
