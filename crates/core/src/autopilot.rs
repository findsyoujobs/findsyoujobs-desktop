//! Autopilot starts applications by itself (`coding-agent/specs/11-applier.md` section 5.8).

use std::time::Duration;

use findsyoujobs_store::autopilot as rows;
use findsyoujobs_store::ops::{self, Moved, RequestedBy, State};
use findsyoujobs_store::{Connection, StoreError, onboarding, settings};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::select;

use crate::applications;
use crate::apply;
use crate::dispatch::{ACTIONS, Caller, Ctx, call};
use crate::documents;
use crate::error::{CoreError, ErrorCode};
use crate::event::an_operation_ended;
use crate::llm::Kind;
use crate::onboarding::Step;
use crate::scoring::Missing;

const LOOK_EVERY: Duration = Duration::from_mins(30);
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// How often autopilot writes 1 resume, and fills 1 form, while the line is lost.
const TRIES: u32 = 3;
/// How an operation fails when the line is lost.
const LOST_LINE: [ErrorCode; 4] = [
    ErrorCode::BrowserFailed,
    ErrorCode::BrowserTimedOut,
    ErrorCode::Network,
    ErrorCode::Timeout,
];

/// What autopilot did last and when it goes on. A time is in milliseconds since 1970, UTC.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Looks {
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub last_at: i64,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub next_at: i64,
    /// How many applications it started in the last 24 hours.
    pub started: u32,
    /// What it needs before it starts any, or null when it has it all.
    pub missing: Option<Missing>,
}

/// What autopilot did last, or `None` while the switch is off or before its first look.
pub(crate) fn looks(
    db: &Connection,
    last_at: Option<i64>,
    now: i64,
) -> Result<Option<Looks>, StoreError> {
    match last_at {
        Some(last_at) if settings::get(db)?.autopilot_apply => Ok(Some(Looks {
            last_at,
            next_at: ops::next_run(Some(last_at), LOOK_EVERY, now).at_ms(),
            started: rows::started(db, now - DAY_MS)?,
            missing: Missing::find(db, Kind::Tailor)?,
        })),
        _ => Ok(None),
    }
}

/// Starts an application for each job that the candidate wants, and then its form, as long as the app runs. Only 1
/// loop runs in the app.
pub async fn watch(ctx: Ctx) {
    let ctx = Ctx {
        caller: Caller::Schedule,
        ..ctx
    };
    let mut events = ctx.events.subscribe();
    let mut last = None;
    loop {
        let now = ctx.clock.now();
        if ops::next_run(last, LOOK_EVERY, now).at_ms() <= now {
            last = Some(now);
            if let Err(error) = look(&ctx).await {
                eprintln!("autopilot could not look for jobs: {error}");
            }
            ctx.schedule.looked_at.send_replace(last);
            applications::changed(&ctx);
        }
        if let Err(error) = start_the_next_form(&ctx).await {
            eprintln!("autopilot could not start a form: {error}");
        }
        select! {
            () = ctx.clock.until(ops::next_run(last, LOOK_EVERY, now)) => {}
            () = ctx.schedule.autopilot_on.notified() => last = None,
            ended = an_operation_ended(&mut events) => if ended.is_err() {
                return;
            },
        }
    }
}

/// Whether the candidate finished onboarding, and the app has a resume and a model that tailors it.
fn may_work(db: &Connection) -> Result<bool, StoreError> {
    let is_onboarded = onboarding::step(db)? == Step::Done.to_string();
    Ok(is_onboarded && Missing::find(db, Kind::Tailor)?.is_none())
}

async fn look(ctx: &Ctx) -> Result<(), CoreError> {
    let wanted = |db: &_| match may_work(db)? {
        true => rows::wanted(db),
        false => Ok(Vec::new()),
    };
    for job in ctx.store.read(wanted).await? {
        if let Err(error) = does(ctx, "jobs.apply", json!({ "id": job })).await {
            eprintln!("autopilot started no application for the job {job}: {error}");
        }
    }
    Ok(())
}

async fn start_the_next_form(ctx: &Ctx) -> Result<(), CoreError> {
    let now = ctx.clock.now();
    let next = move |db: &_| match may_work(db)? {
        true => rows::next_form(db, now),
        false => Ok(None),
    };
    let Some(due) = ctx.store.read(next).await? else {
        return Ok(());
    };
    let id = due.application_id;
    let started = match due.needs_resume {
        true => does(ctx, "documents.generate", json!({ "application_id": id })).await,
        false => does(ctx, "apply.start", json!({ "id": id })).await,
    };
    if let Err(error) = &started
        && error.code() != ErrorCode::AutopilotOff
    {
        let give_up = move |db: &_| rows::set_due(db, &id, None);
        ctx.store.write(give_up).await?;
    }
    started
}

async fn does(ctx: &Ctx, action: &str, input: Value) -> Result<(), CoreError> {
    call(ACTIONS, ctx.clone(), action, input).await.map(drop)
}

/// Comes in the write that ends an operation. A resume or a form of autopilot that ended with the line is due again
/// after a while.
pub(crate) fn ended(db: &Connection, ended: &Moved, now: i64) -> Result<(), StoreError> {
    if ended.state == State::Failed
        && [documents::KIND, apply::KIND].contains(&ended.kind.as_str())
        && let Some(operation) = ops::get(db, &ended.id)?
        && operation.requested_by == RequestedBy::Schedule
        && let (Some(id), Some(code)) = (operation.subject.application_id, operation.error_code)
        && LOST_LINE.iter().any(|lost| lost.to_string() == code)
    {
        let at = ops::next_run(Some(now), LOOK_EVERY, now).at_ms();
        rows::try_again(db, &id, at, &ended.kind, TRIES)?;
    }
    Ok(())
}

/// Stops the form that autopilot has open. It goes on once the candidate turns the switch on again. A page that the
/// candidate drives stays with them.
pub(crate) async fn stop(ctx: &Ctx) -> Result<(), CoreError> {
    let (now, taken) = (ctx.clock.now(), ctx.live.taken());
    let take_back = move |db: &_| {
        let mut open = rows::open(db)?;
        open.retain(|(_, application)| !taken.contains(application));
        for (_, application) in &open {
            rows::set_due(db, application, Some(now))?;
        }
        Ok(open)
    };
    for (operation, _) in ctx.store.write(take_back).await? {
        ctx.runner.cancel(&operation).await?;
    }
    Ok(())
}
