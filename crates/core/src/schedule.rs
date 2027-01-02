//! The scan that starts by itself (`coding-agent/specs/05-discovery.md`, R5.20).

use std::fmt;
use std::time::Duration;

use findsyoujobs_store::ops::{self, RequestedBy};
use findsyoujobs_store::{Connection, DueAt, StoreError, onboarding, prefs};
use futures_util::future::OptionFuture;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::{Notify, watch};

use crate::dispatch::Ctx;
use crate::error::CoreError;
use crate::onboarding::Step;
use crate::scan;
use crate::settings::known;

const HOUR: Duration = Duration::from_hours(1);

/// How often the app scans by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ScanEvery {
    Hour,
    FourHours,
    Day,
    /// 1 scan each time the app opens, and none later.
    AppOpen,
    /// Only the user starts a scan.
    Off,
}

impl fmt::Display for ScanEvery {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl ScanEvery {
    fn interval(self) -> Option<Duration> {
        match self {
            Self::Hour => Some(HOUR),
            Self::FourHours => Some(HOUR * 4),
            Self::Day => Some(HOUR * 24),
            Self::AppOpen | Self::Off => None,
        }
    }
}

/// What the schedule waits for besides the time.
#[derive(Default)]
pub struct Signals {
    /// The window drew its first screen.
    pub(crate) shown: Notify,
    /// The user picked how often the app scans.
    pub(crate) changed: Notify,
    /// The user turned "Submit on autopilot" on.
    pub(crate) autopilot_on: Notify,
    /// When autopilot last looked for jobs, in milliseconds since 1970, UTC.
    pub(crate) looked_at: watch::Sender<Option<i64>>,
}

/// What says when the next scan is due.
#[derive(PartialEq, Eq)]
pub(crate) struct Plan {
    pub every: ScanEvery,
    /// Whether the user finished onboarding and no scan is queued or runs.
    is_free: bool,
    /// The scan that ended last, whatever its end, and when.
    last: Option<(String, i64)>,
}

impl Plan {
    pub fn read(db: &Connection) -> Result<Result<Self, CoreError>, StoreError> {
        let is_onboarded = onboarding::step(db)? == Step::Done.to_string();
        let every = prefs::get(db)?.scan_every;
        let is_free = is_onboarded && !ops::is_open(db, scan::KIND)?;
        let last = ops::last_end(db, scan::KIND)?;
        Ok(known("scan_every", &every).map(|every| Self {
            every,
            is_free,
            last,
        }))
    }

    /// When the next scan is due, or `None` while the app plans none or 1 still runs.
    pub fn next(&self, now: i64) -> Option<DueAt> {
        let every = self.every.interval().filter(|_| self.is_free)?;
        let last = self.last.as_ref().map(|(_, at)| *at);
        Some(ops::next_run(last, every, now))
    }
}

/// Starts a scan at each due time, from the moment the window drew. Only 1 loop runs in the app.
pub async fn watch(ctx: Ctx) {
    ctx.schedule.shown.notified().await;
    let mut is_first = true;
    loop {
        match turn(&ctx, is_first).await {
            Ok(()) => is_first = false,
            Err(error) => {
                eprintln!("the app could not plan its next scan: {error}");
                let now = ctx.clock.now();
                ctx.clock.until(ops::next_run(Some(now), HOUR, now)).await;
            }
        }
    }
}

/// Waits for the next due time or for another interval, and starts the scan that is due.
async fn turn(ctx: &Ctx, is_first: bool) -> Result<(), CoreError> {
    let plan = ctx.store.read(Plan::read).await??;
    if is_first && plan.every == ScanEvery::AppOpen {
        return start(ctx, plan).await;
    }
    let now = ctx.clock.now();
    let look_again = |every| ops::next_run(Some(now), every, now);
    let due = plan
        .next(now)
        .or_else(|| plan.every.interval().map(look_again));
    let due = OptionFuture::from(due.map(|due| ctx.clock.until(due)));
    tokio::select! {
        () = ctx.schedule.changed.notified() => Ok(()),
        Some(()) = due => start(ctx, plan).await,
    }
}

/// Queues a scan, unless another one began or ended, or the interval changed, since `plan`.
async fn start(ctx: &Ctx, plan: Plan) -> Result<(), CoreError> {
    let is_still_due = move |db: &Connection, _: &str| {
        let now = Plan::read(db)?;
        Ok(plan.is_free && now.is_ok_and(|now| now == plan))
    };
    ctx.runner
        .submit_if(scan::KIND, RequestedBy::Schedule, json!({}), is_still_due)
        .await
}
