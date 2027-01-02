mod employer;
mod limits;
mod pitch;
mod plan;
mod referrals;
mod runs;
mod site;
mod words;

use std::pin::pin;
use std::time::Duration;

use findsyoujobs_cdp::page::Page;
use findsyoujobs_people::{Budget, Membership, Meter, Window};
use findsyoujobs_store::ops::{self, RequestedBy, State, Subject};
use findsyoujobs_store::people::{self as store, Account, AccountState, BackOff, Pause, Signal};
use findsyoujobs_store::{Connection, DueAt, StoreError, applications};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::select;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;

use crate::app::NoInput;
use crate::apply;
use crate::browser::Jar;
use crate::clock::Deadline;
use crate::dispatch::{Caller, Ctx};
use crate::error::{CoreError, ErrorCode};
use crate::event::Event;
use crate::settings::named;

pub(crate) use pitch::{label, pitch};
pub use plan::WaitEnd;
use plan::{Desk, Due, Step, Work};
pub use referrals::{
    AskInput, CompanyInput, ContactInput, JobReferral, ReferralPerson, Referrals, SentAsk,
    Standing, TheirReply, discover, list, never_ask, resolve_company, start, stop_ask,
};
pub(crate) use runs::{check, find, read, send, sign_in};
pub use site::{Module, built_in};

/// The kinds of operation that work on the site.
pub const CHECK: &str = "people_check";
pub const SIGN_IN: &str = "people_sign_in";
pub const FIND: &str = "people_find";
pub const SEND: &str = "people_send";
pub const READ: &str = "people_read";
/// The kinds that ask a model.
pub const PITCH: &str = "referral_pitch";
pub const REPLY: &str = "referral_reply";

const LOOK_EVERY: Duration = Duration::from_hours(1);

/// The candidate's account on the site, and what they chose for the asks. A time is in milliseconds
/// since 1970, UTC.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct PeopleAccount {
    /// The site's name, or null when this build has no module for one.
    pub site: Option<String>,
    /// The site's own list of the invites that wait, where the candidate takes one back.
    pub sent_url: Option<String>,
    pub state: AccountState,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub state_since: i64,
    /// The candidate's name there.
    pub name: String,
    /// When the app last read the session as working.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub checked_at: Option<i64>,
    /// When it last read the replies.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub read_at: Option<i64>,
    /// What stops work there now: 1 pause of all work, or 1 for each kind that met a limit.
    pub pauses: Vec<SitePause>,
    /// When the site takes the next people search, or null when it takes one now or names no time.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub next_search_at: Option<i64>,
    pub meters: Vec<MeterUse>,
    pub settings: PeopleSettings,
    /// The operation that shows the sign-in page now.
    pub signing_in: Option<String>,
    /// Whether the app reads the session or the replies now.
    pub is_reading: bool,
}

/// What the site showed, and until when the app stays away from it.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct SitePause {
    pub signal: Signal,
    /// What a limit stops. Any other signal stops all work.
    pub meter: Option<LimitOn>,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub since: i64,
    /// Null when the site says that it lasts for good.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub until: Option<i64>,
}

/// What the site takes no more of, when it names a limit.
#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum LimitOn {
    Invites,
    Messages,
    Searches,
}

/// What an account spends on the site.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PeopleMeter {
    Notes,
    Invites,
    Messages,
}

/// How much of 1 meter is used.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct MeterUse {
    pub meter: PeopleMeter,
    pub windows: Vec<WindowUse>,
    /// Whether a signal of the site stops it. It goes on once the app has read the site after the pause.
    pub is_paused: bool,
    /// When the account may do the next one. Null says that it may now, or with `is_paused` that nobody
    /// knows yet.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub free_at: Option<i64>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct WindowUse {
    pub span: PeopleWindow,
    pub used: u32,
    /// How many the app does now.
    pub most: u32,
    /// How many it does while no signal of the site has lowered the number.
    pub usual: u32,
    /// The number that the candidate set by hand, which takes the place of the app's estimate.
    pub own: Option<u32>,
}

/// How far back a budget looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PeopleWindow {
    Hour,
    Day,
    Week,
    Month,
}

/// What the candidate pays the site for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PeopleMembership {
    Free,
    Premium,
    SalesNavigator,
    RecruiterLite,
}

/// The choices of Settings, Referrals.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct PeopleSettings {
    /// Whether the app asks people for a referral at all.
    pub asks_first: bool,
    /// Whether the note of an invite carries the ask. If not, the ask follows the accept.
    pub note_asks: bool,
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 4)))]
    pub people_per_job: u8,
    #[cfg_attr(feature = "schema", schemars(range(max = 3)))]
    pub wait_days: u8,
    pub membership: PeopleMembership,
    /// How much of the site's estimated limit the app may use.
    #[cfg_attr(feature = "schema", schemars(range(min = 10, max = 100)))]
    pub risk_pct: u8,
    pub back_off: BackOff,
}

/// The input of `people.set`. A field it leaves out stays as it is.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PeoplePatch {
    /// Only the user changes it.
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "bool"))]
    pub asks_first: Option<bool>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "bool"))]
    pub note_asks: Option<bool>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "u8", range(min = 1, max = 4)))]
    pub people_per_job: Option<u8>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "u8", range(max = 3)))]
    pub wait_days: Option<u8>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "PeopleMembership"))]
    pub membership: Option<PeopleMembership>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "u8", range(min = 10, max = 100)))]
    pub risk_pct: Option<u8>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "BackOff"))]
    pub back_off: Option<BackOff>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "OwnLimit"))]
    pub limit: Option<OwnLimit>,
}

/// A limit that the candidate sets by hand. A change of `membership` takes every one away.
#[derive(Clone, Copy, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct OwnLimit {
    pub meter: PeopleMeter,
    pub span: PeopleWindow,
    /// Null brings the app's estimate back.
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 1_000)))]
    pub most: Option<u32>,
}

impl LimitOn {
    const ALL: [Self; 3] = [Self::Invites, Self::Messages, Self::Searches];

    fn meter(self) -> Meter {
        match self {
            Self::Invites => Meter::Invites,
            Self::Messages => Meter::Messages,
            Self::Searches => Meter::Searches,
        }
    }
}

impl PeopleMeter {
    const ALL: [Self; 3] = [Self::Notes, Self::Invites, Self::Messages];

    fn meter(self) -> Meter {
        match self {
            Self::Notes => Meter::Notes,
            Self::Invites => Meter::Invites,
            Self::Messages => Meter::Messages,
        }
    }
}

impl From<Window> for PeopleWindow {
    fn from(window: Window) -> Self {
        match window {
            Window::Hour => Self::Hour,
            Window::Day => Self::Day,
            Window::Week => Self::Week,
            Window::Month => Self::Month,
        }
    }
}

impl From<PeopleWindow> for Window {
    fn from(window: PeopleWindow) -> Self {
        match window {
            PeopleWindow::Hour => Self::Hour,
            PeopleWindow::Day => Self::Day,
            PeopleWindow::Week => Self::Week,
            PeopleWindow::Month => Self::Month,
        }
    }
}

impl From<PeopleMembership> for Membership {
    fn from(membership: PeopleMembership) -> Self {
        match membership {
            PeopleMembership::Free => Self::Free,
            PeopleMembership::Premium => Self::Premium,
            PeopleMembership::SalesNavigator => Self::SalesNavigator,
            PeopleMembership::RecruiterLite => Self::RecruiterLite,
        }
    }
}

impl From<Membership> for PeopleMembership {
    fn from(membership: Membership) -> Self {
        match membership {
            Membership::Free => Self::Free,
            Membership::Premium => Self::Premium,
            Membership::SalesNavigator => Self::SalesNavigator,
            Membership::RecruiterLite => Self::RecruiterLite,
        }
    }
}

fn changed(ctx: &Ctx) {
    if let Err(error) = ctx.events.send(Event::PeopleChanged) {
        eprintln!("nobody heard that the people changed: {error}");
    }
}

fn uses(
    desk: &Desk,
    usual: &[Budget],
    budgets: &[Budget],
    own: &[Budget],
    now: i64,
) -> Vec<MeterUse> {
    let uses = PeopleMeter::ALL.map(|meter| {
        let of = meter.meter();
        let windows = budgets.iter().zip(usual);
        let windows = windows.filter(|(budget, _)| budget.meter == of);
        let windows = windows.map(|(budget, usual)| WindowUse {
            span: budget.window.into(),
            used: limits::used(of, budget.window, &desk.spends, now),
            most: budget.most,
            usual: usual.most,
            own: own
                .iter()
                .find(|own| (own.meter, own.window) == (of, budget.window))
                .map(|own| own.most),
        });
        MeterUse {
            meter,
            windows: windows.collect(),
            is_paused: desk.stops(of).next().is_some(),
            free_at: desk.free_at(of, budgets, now).filter(|at| *at > now),
        }
    });
    uses.into_iter()
        .filter(|one| !one.windows.is_empty())
        .collect()
}

fn next_opening(desk: &Desk, budgets: &[Budget], now: i64) -> Option<i64> {
    let meters = PeopleMeter::ALL.map(PeopleMeter::meter).into_iter();
    let of_meters = meters
        .chain([Meter::Searches])
        .filter_map(|meter| limits::free_at(meter, budgets, &desk.spends, now));
    let open = desk
        .pauses
        .iter()
        .filter(|pause| pause.cleared_at.is_none());
    let all = of_meters.chain(open.filter_map(|pause| pause.until_at));
    all.filter(|at| *at > now).min()
}

fn pauses_now(desk: &Desk) -> Vec<SitePause> {
    let shown = |pause: &Pause, meter| SitePause {
        signal: pause.signal,
        meter,
        since: pause.started_at,
        until: pause.until_at,
    };
    if let Some(pause) = limits::stops_all(&desk.pauses) {
        return vec![shown(pause, None)];
    }
    limits::limits(&desk.pauses)
        .map(|(on, pause)| shown(pause, Some(on)))
        .collect()
}

fn settings(account: &Account) -> Result<PeopleSettings, CoreError> {
    Ok(PeopleSettings {
        asks_first: account.asks_first,
        note_asks: account.note_asks,
        people_per_job: account.people_per_job,
        wait_days: account.wait_days,
        membership: limits::choices(account)?.membership.into(),
        risk_pct: account.risk_pct,
        back_off: account.back_off,
    })
}

async fn account_of(ctx: &Ctx, desk: &Desk) -> Result<PeopleAccount, CoreError> {
    let now = ctx.clock.now();
    let module = ctx.people.as_ref();
    let (meters, next_search_at) = match module {
        Some(_) => {
            let choices = limits::choices(&desk.account)?;
            let own = choices.overrides.clone();
            let usual = site::usual_budgets(ctx, choices).await?;
            let back_off = desk.account.back_off;
            let budgets = limits::lowered(usual.clone(), &desk.pauses, back_off, now)?;
            let next_search_at = desk.free_at(Meter::Searches, &budgets, now);
            (uses(desk, &usual, &budgets, &own, now), next_search_at)
        }
        None => (Vec::new(), None),
    };
    let account = &desk.account;
    Ok(PeopleAccount {
        site: module.map(|module| module.name.to_owned()),
        sent_url: module.map(|module| format!("{}{}", module.origin, module.sent)),
        state: account.state,
        state_since: account.state_since,
        name: account.name.clone(),
        checked_at: account.checked_at,
        read_at: account.read_at,
        pauses: pauses_now(desk),
        next_search_at: next_search_at.filter(|at| *at > now),
        meters,
        settings: settings(account)?,
        signing_in: desk.signing_in.clone(),
        is_reading: desk.is_reading,
    })
}

async fn desk(ctx: &Ctx) -> Result<Desk, CoreError> {
    let now = ctx.clock.now();
    Ok(ctx.store.read(move |db| Desk::read(db, now)).await?)
}

pub async fn get(ctx: Ctx, _input: NoInput) -> Result<PeopleAccount, CoreError> {
    let desk = desk(&ctx).await?;
    account_of(&ctx, &desk).await
}

async fn ask_once(
    ctx: &Ctx,
    kind: &'static str,
    subject: Subject,
    input: Value,
) -> Result<(), CoreError> {
    let find = move |db: &Connection| {
        let is_open = match &subject.application_id {
            Some(id) => {
                let mut tries = store::tries(db, kind)?.into_iter();
                tries.any(|one| &one.application_id == id && one.ended_at.is_none())
            }
            None => ops::is_open(db, kind)?,
        };
        Ok((!is_open).then_some((subject, input)).into_iter().collect())
    };
    ctx.runner.submit_batch(kind, &ctx.caller, find).await
}

/// Shows the site's sign-in page and waits until the candidate is through. It connects the account, and
/// it signs in again after the site signed the candidate out.
pub async fn connect(ctx: Ctx, input: NoInput) -> Result<PeopleAccount, CoreError> {
    site::module(&ctx)?;
    ask_once(&ctx, SIGN_IN, Subject::default(), json!({})).await?;
    get(ctx, input).await
}

/// Forgets the session. The asks that did not go out wait for the next one.
pub async fn disconnect(ctx: Ctx, input: NoInput) -> Result<PeopleAccount, CoreError> {
    let origin = site::module(&ctx)?.origin.clone();
    for kind in [SIGN_IN, CHECK, FIND, SEND, READ] {
        ctx.runner.cancel_all(kind).await?;
    }
    let tab = ctx.browser.open(Jar::Profile).await?;
    let forget = |page: Page| async move { page.forget(&origin).await };
    let forgot = tab.run(Deadline::PAGE_ACTION, forget).await;
    tab.close().await?;
    forgot?;
    site::forget_pages(&ctx).await?;
    let now = ctx.clock.now();
    let keep = move |db: &Connection| {
        let mut account = store::account(db)?;
        account.state = AccountState::Off;
        account.state_since = now;
        account.name = String::new();
        account.checked_at = None;
        store::set_account(db, &account)
    };
    ctx.store.write(keep).await?;
    changed(&ctx);
    get(ctx, input).await
}

/// Reads now whether the session works.
pub async fn check_now(ctx: Ctx, input: NoInput) -> Result<PeopleAccount, CoreError> {
    allowed(&ctx, Work::Check).await?;
    ask_once(&ctx, CHECK, Subject::default(), json!({})).await?;
    get(ctx, input).await
}

/// Reads now who accepted and who replied.
pub async fn sync(ctx: Ctx, input: NoInput) -> Result<PeopleAccount, CoreError> {
    allowed(&ctx, Work::Look).await?;
    ask_once(&ctx, READ, Subject::default(), json!({})).await?;
    get(ctx, input).await
}

async fn connected(ctx: &Ctx) -> Result<Account, CoreError> {
    site::module(ctx)?;
    let account = ctx.store.read(store::account).await?;
    if account.state == AccountState::Off {
        let detail = "no account is connected";
        return Err(CoreError::new(ErrorCode::PeopleOff, detail));
    }
    Ok(account)
}

async fn allowed(ctx: &Ctx, work: Work) -> Result<(), CoreError> {
    let budgets = site::budgets(ctx).await?;
    let desk = desk(ctx).await?;
    desk.allows(work, &budgets, ctx.clock.now())
}

/// Keeps a search that ended from running again by itself. Work of any other kind waits for no write.
pub(crate) async fn give_up(ctx: &Ctx, id: &str) -> Result<(), CoreError> {
    let (asked, id) = (id.to_owned(), id.to_owned());
    let asked = ctx.store.read(move |db| ops::get(db, &asked)).await?;
    if asked.is_none_or(|asked| asked.kind != FIND) {
        return Ok(());
    }
    let search = move |db: &Connection| {
        let search = plan::search_to_repeat(db, &id)?;
        Ok(search.into_iter().collect())
    };
    Ok(ctx.runner.cancel_each(search, || ()).await?)
}

/// Goes on after a check of the site, when the candidate says so.
pub async fn resume(ctx: Ctx, input: NoInput) -> Result<PeopleAccount, CoreError> {
    let now = ctx.clock.now();
    let go_on = move |db: &Connection| {
        let mut account = store::account(db)?;
        if account.state == AccountState::ToContinue {
            account.state = AccountState::Connected;
            account.state_since = now;
            store::set_account(db, &account)?;
        }
        Ok(())
    };
    ctx.store.write(go_on).await?;
    changed(&ctx);
    get(ctx, input).await
}

async fn takes(ctx: &Ctx, OwnLimit { meter, span, most }: OwnLimit) -> Result<bool, CoreError> {
    let of = (meter.meter(), Window::from(span));
    let budgets = site::budgets(ctx).await?;
    let is_counted = budgets.iter().any(|one| (one.meter, one.window) == of);
    Ok(is_counted && most.is_none_or(|most| (1..=1_000).contains(&most)))
}

/// Changes the choices of Settings, Referrals, that `patch` names.
pub async fn set(ctx: Ctx, patch: PeoplePatch) -> Result<PeopleAccount, CoreError> {
    if patch.asks_first.is_some() && matches!(ctx.caller, Caller::Agent(_)) {
        let detail = "only the user turns the asks for referrals on or off";
        return Err(CoreError::new(ErrorCode::OnlyTheUser, detail));
    }
    let is_offered = patch
        .people_per_job
        .is_none_or(|people| (1..=4).contains(&people))
        && patch.wait_days.is_none_or(|days| days <= 3)
        && patch.risk_pct.is_none_or(|pct| (10..=100).contains(&pct))
        && match patch.limit {
            Some(limit) => takes(&ctx, limit).await?,
            None => true,
        };
    if !is_offered {
        let detail = "a choice is outside what Settings offers";
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    let membership = patch.membership.map(|membership| {
        let membership = json!(Membership::from(membership));
        membership.as_str().unwrap_or_default().to_owned()
    });
    let keep = move |db: &Connection| {
        let mut account = store::account(db)?;
        if let Some(membership) = membership
            && account.membership != membership
        {
            account.overrides = json!([]);
            account.membership = membership;
        }
        account.asks_first = patch.asks_first.unwrap_or(account.asks_first);
        account.note_asks = patch.note_asks.unwrap_or(account.note_asks);
        account.people_per_job = patch.people_per_job.unwrap_or(account.people_per_job);
        account.wait_days = patch.wait_days.unwrap_or(account.wait_days);
        account.risk_pct = patch.risk_pct.unwrap_or(account.risk_pct);
        account.back_off = patch.back_off.unwrap_or(account.back_off);
        if let Some(OwnLimit { meter, span, most }) = patch.limit {
            match limits::with_own(&account, (meter.meter(), span.into()), most) {
                Ok(overrides) => account.overrides = overrides,
                Err(error) => return Ok(Err(error)),
            }
        }
        store::set_account(db, &account).map(Ok)
    };
    ctx.store.write(keep).await??;
    changed(&ctx);
    get(ctx, NoInput {}).await
}

/// Does what is due for the referrals, as long as the app runs. Only 1 loop runs in the app.
pub async fn watch(ctx: Ctx) {
    if ctx.people.is_none() {
        return;
    }
    let mut events = ctx.events.subscribe();
    let mut opens_at = None;
    loop {
        let next = match turn(&ctx, &mut opens_at).await {
            Ok(next) => next,
            Err(error) => {
                eprintln!("the app could not plan its referrals: {error}");
                let now = ctx.clock.now();
                ops::next_run(Some(now), LOOK_EVERY, now)
            }
        };
        let mut woken = pin!(news(&mut events));
        select! {
            is_open = &mut woken => if !is_open { return },
            () = ctx.clock.until(next) => {}
        }
    }
}

async fn news(events: &mut Receiver<Event>) -> bool {
    loop {
        match events.recv().await {
            Ok(Event::PeopleChanged) | Err(RecvError::Lagged(_)) => return true,
            Ok(Event::OperationChanged { kind, state, .. })
                if is_ours(&kind) && !matches!(state, State::Queued | State::Running) =>
            {
                return true;
            }
            Ok(_) => {}
            Err(RecvError::Closed) => return false,
        }
    }
}

fn is_ours(kind: &str) -> bool {
    [CHECK, SIGN_IN, FIND, SEND, READ, PITCH, REPLY, apply::KIND].contains(&kind)
}

async fn turn(ctx: &Ctx, opens_at: &mut Option<i64>) -> Result<DueAt, CoreError> {
    let budgets = site::budgets(ctx).await?;
    let now = ctx.clock.now();
    let (tidy_budgets, look_budgets) = (budgets.clone(), budgets.clone());
    let look = move |db: &Connection| {
        let is_changed = plan::tidy(db, &tidy_budgets, now)?;
        let desk = Desk::read(db, now)?;
        let opens = next_opening(&desk, &look_budgets, now);
        Ok((is_changed, desk.dues(&look_budgets, now), opens))
    };
    let (is_changed, dues, opens) = ctx.store.write(look).await?;
    let has_opened = opens_at.is_some_and(|at| at <= now);
    *opens_at = opens;
    if is_changed || has_opened {
        changed(ctx);
    }
    let mut next = LOOK_EVERY;
    if let Some(at) = opens {
        next = next.min(Duration::from_millis((at - now).unsigned_abs()));
    }
    for Due { step, at } in dues {
        if at <= now {
            take(ctx, step, budgets.clone(), now).await?;
        } else {
            next = next.min(Duration::from_millis((at - now).unsigned_abs()));
        }
    }
    Ok(ops::next_run(Some(now), next, now))
}

async fn take(ctx: &Ctx, step: Step, budgets: Vec<Budget>, now: i64) -> Result<(), CoreError> {
    let wanted = step.clone();
    let is_due = move |db: &Connection| {
        plan::tidy(db, &budgets, now)?;
        let dues = Desk::read(db, now)?.dues(&budgets, now);
        Ok::<_, StoreError>(dues.iter().any(|due| due.step == wanted && due.at <= now))
    };
    if let Step::Find {
        repeats: Some(last),
        ..
    } = &step
    {
        return ctx.runner.repeat_if(last, is_due).await;
    }
    let kind = match &step {
        Step::Check => CHECK,
        Step::Settle(_) | Step::Send(_) => SEND,
        Step::Read => READ,
        Step::Find { .. } => FIND,
        Step::Pitch(_) => PITCH,
        Step::Label(_) => REPLY,
        Step::Apply(_) => apply::KIND,
    };
    let ends_a_wait = matches!(step, Step::Apply(_));
    let find = move |db: &Connection| {
        if !is_due(db)? {
            return Ok(Vec::new());
        }
        work(db, step, now)
    };
    ctx.runner
        .submit_batch(kind, RequestedBy::App, find)
        .await?;
    if ends_a_wait {
        changed(ctx);
    }
    Ok(())
}

fn work(db: &Connection, step: Step, now: i64) -> Result<Vec<(Subject, Value)>, StoreError> {
    let of_application = |id: String| Subject {
        application_id: Some(id),
        ..Subject::default()
    };
    Ok(match step {
        Step::Check | Step::Read => vec![(Subject::default(), json!({}))],
        Step::Settle(ask_id) | Step::Send(ask_id) => {
            let subject = match store::get_ask(db, &ask_id)? {
                Some(ask) => of_application(ask.application_id),
                None => Subject::default(),
            };
            vec![(subject, runs::input(runs::AboutAsk { ask_id }))]
        }
        Step::Find {
            application: id, ..
        }
        | Step::Pitch(id) => {
            vec![(of_application(id.clone()), json!({ "id": id }))]
        }
        Step::Label(replies) => {
            let one = |id: String| (Subject::default(), json!({ "id": id }));
            replies.into_iter().map(one).collect()
        }
        Step::Apply(id) => {
            store::end(db, &id, now)?;
            let to = applications::Stage::Queued;
            applications::change_stage(db, &id, to, RequestedBy::App, now)?;
            apply::due(db, &id)?.into_iter().collect()
        }
    })
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::sync::Arc;

    use findsyoujobs_store::Store;
    use tempfile::TempDir;

    use super::*;
    use crate::clock::{Clock, Seam};

    const NOW: i64 = 1_000 * 60 * 60 * 1_000;

    fn heard(events: &mut Receiver<Event>) -> bool {
        matches!(events.try_recv(), Ok(Event::PeopleChanged))
    }

    fn core(folder: &TempDir) -> Result<(Ctx, Seam), Box<dyn Error>> {
        let (clock, seam) = Clock::seam(NOW, 0);
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx {
            people: built_in(),
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(clock))?
        };
        Ok((ctx, seam))
    }

    /// The app plans again at `NOW + wait` and tells the screens then, and not before.
    async fn is_told_after(ctx: &Ctx, seam: &Seam, wait: Duration) -> Result<(), Box<dyn Error>> {
        let (mut events, mut opens_at) = (ctx.events.subscribe(), None);
        let next = turn(ctx, &mut opens_at).await?;
        assert_eq!(next, ops::next_run(Some(NOW), wait.min(LOOK_EVERY), NOW));
        assert!(!heard(&mut events), "the app told of nothing");
        seam.run(wait.saturating_sub(Duration::from_millis(1)));
        turn(ctx, &mut opens_at).await?;
        assert!(!heard(&mut events), "the app told too early");
        seam.run(Duration::from_millis(1));
        turn(ctx, &mut opens_at).await?;
        assert!(heard(&mut events), "nobody heard of the end");
        turn(ctx, &mut opens_at).await?;
        assert!(!heard(&mut events), "the app told 2 times");
        Ok(())
    }

    #[tokio::test]
    async fn r12_7_the_screens_hear_when_the_site_takes_the_next_search_or_ask()
    -> Result<(), Box<dyn Error>> {
        for meter in [Meter::Searches, Meter::Notes, Meter::Messages] {
            let folder = TempDir::new()?;
            let (ctx, seam) = core(&folder)?;
            let budgets = site::budgets(&ctx).await?;
            let mut of_meter = budgets.iter().filter(|budget| budget.meter == meter);
            let budget = *of_meter.next().ok_or("the site has no such limit")?;
            let all = move |db: &Connection| {
                (0..budget.most).try_for_each(|_| store::spend(db, meter.name(), None, NOW))
            };
            ctx.store.write(all).await?;
            let wait = Duration::from_millis(budget.window.ms().unsigned_abs());
            is_told_after(&ctx, &seam, wait).await?;
        }
        Ok(())
    }

    fn pause(signal: Signal, meter: Option<Meter>) -> Pause {
        Pause {
            signal,
            meter: meter.map(|meter| meter.name().to_owned()),
            counted: json!([]),
            wait_ms: 600_000,
            started_at: NOW,
            until_at: Some(NOW + 600_000),
            cleared_at: None,
        }
    }

    #[tokio::test]
    async fn r12_7_the_screens_hear_when_a_pause_ends() -> Result<(), Box<dyn Error>> {
        for (signal, meter) in [
            (Signal::Limit, Some(Meter::Invites)),
            (Signal::Throttled, None),
        ] {
            let folder = TempDir::new()?;
            let (ctx, seam) = core(&folder)?;
            let wait = Duration::from_mins(10);
            let pause = pause(signal, meter);
            let keep = move |db: &Connection| store::pause(db, &pause);
            ctx.store.write(keep).await?;
            is_told_after(&ctx, &seam, wait).await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn r12_7_a_pause_of_all_work_is_the_only_one_that_the_account_names()
    -> Result<(), Box<dyn Error>> {
        let folder = TempDir::new()?;
        let (ctx, _) = core(&folder)?;
        let both = |db: &Connection| {
            store::pause(db, &pause(Signal::Limit, Some(Meter::Invites)))?;
            let named = |db| {
                let named = pauses_now(&Desk::read(db, NOW)?).into_iter();
                Ok::<_, StoreError>(named.map(|one| one.signal).collect::<Vec<_>>())
            };
            let before = named(db)?;
            store::pause(db, &pause(Signal::Throttled, None))?;
            Ok([before, named(db)?])
        };
        let named = ctx.store.write(both).await?;
        assert_eq!(named, [[Signal::Limit], [Signal::Throttled]]);
        Ok(())
    }

    #[tokio::test]
    async fn r12_3_an_account_from_before_the_end_of_a_sign_in_says_that_the_sign_in_is_open()
    -> Result<(), Box<dyn Error>> {
        let folder = TempDir::new()?;
        let (ctx, _) = core(&folder)?;
        let opened = connect(ctx.clone(), NoInput {}).await?.signing_in;
        assert!(opened.is_some());
        let before = desk(&ctx).await?;
        ctx.runner.cancel_all(SIGN_IN).await?;
        assert_eq!(account_of(&ctx, &before).await?.signing_in, opened);
        assert_eq!(get(ctx, NoInput {}).await?.signing_in, None);
        Ok(())
    }

    #[tokio::test]
    async fn r12_5_a_choice_that_changes_before_the_count_makes_the_app_read_the_limits_again()
    -> Result<(), Box<dyn Error>> {
        let folder = TempDir::new()?;
        let (ctx, _) = core(&folder)?;
        let read = |db: &Connection| Desk::read(db, NOW);
        let mut desk = ctx.store.read(read).await?;
        let choices = limits::choices(&desk.account)?;
        let usual = vec![Budget {
            meter: Meter::Invites,
            window: Window::Day,
            most: 13,
        }];
        let read_for = |desk: &Desk| site::budgets_for(desk, &choices, usual.clone(), NOW);
        assert_eq!(read_for(&desk)?, Some(usual.clone()));
        desk.account.risk_pct -= 10;
        assert_eq!(read_for(&desk)?, None);
        Ok(())
    }

    #[tokio::test]
    async fn r12_7_a_repeat_is_queued_only_while_it_is_due_and_for_whoever_asked_first()
    -> Result<(), Box<dyn Error>> {
        let folder = TempDir::new()?;
        let (ctx, _) = core(&folder)?;
        for (id, by) in [
            ("by-hand", RequestedBy::User),
            ("by-casey", RequestedBy::Agent),
        ] {
            let stopped = move |db: &Connection| {
                let subject = Subject {
                    application_id: Some(id.to_owned()),
                    ..Subject::default()
                };
                let new = ops::New {
                    id: id.to_owned(),
                    kind: FIND.to_owned(),
                    requested_by: by,
                    subject,
                    input: json!({ "page": 2 }),
                    retry_of: None,
                    batch_id: None,
                    parent_id: None,
                    created_at: NOW,
                };
                ops::enqueue(db, &new)?;
                ops::claim(db, id, NOW)?;
                let end = ops::End::Failed {
                    code: ErrorCode::PeoplePaused.to_string(),
                    detail: String::new(),
                };
                ops::end(db, id, State::Running, &end, NOW, 0).map(drop)
            };
            ctx.store.write(stopped).await?;
            let last = move |db: &Connection| {
                let mut finds = store::tries(db, FIND)?.into_iter();
                let last = finds.find(|last| last.application_id == id);
                let Some(last) = last else { return Ok(None) };
                let input = ops::input(db, &last.id)?;
                Ok(Some((last.state, last.requested_by, last.repeats, input)))
            };
            let input = json!({ "page": 2 });
            ctx.runner.repeat_if(id, |_| Ok(false)).await?;
            let stopped = Some((State::Failed, by, None, input.clone()));
            assert_eq!(ctx.store.read(last).await?, stopped);
            ctx.runner.repeat_if(id, |_| Ok(true)).await?;
            let repeat = Some((State::Queued, by, Some(State::Failed), input));
            assert_eq!(ctx.store.read(last).await?, repeat);
        }
        Ok(())
    }
}
