use std::io::ErrorKind;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_cdp::pace;
use findsyoujobs_cdp::page::{MousePath, Page, PathStep, WheelTurn};
use findsyoujobs_people::{
    Act, Arrival, Ask, Broke, Budget, Choices, Fault, Found, FromModule, Meter, ModuleEnd, Move,
    Request, Stroke, ToModule, Turn, Who, channel,
};
use findsyoujobs_store::people as store;
use findsyoujobs_store::{Connection, StoreError};
use serde_json::{Value, json};
use tokio::select;

use super::limits;
use super::plan::{Desk, Work};
use crate::browser::{
    BrowserError, Jar, Keystroke, Leave, Node, PageError, Tab, TypingPlan, Watched,
};
use crate::clock::Deadline;
use crate::dispatch::{BoxFuture, Ctx};
use crate::error::{CoreError, ErrorCode};
use crate::runner::kinds::OpCtx;

const SPARE: Duration = Duration::from_secs(5);

const PAGES: &str = "people-pages";

const WHOLE_PAGE: &str = "() => {
    const roots = [];
    const walk = (root) => {
        for (const { shadowRoot } of root.querySelectorAll('*')) {
            if (shadowRoot === null) continue;
            roots.push(shadowRoot);
            walk(shadowRoot);
        }
    };
    walk(document);
    return [[document.documentElement, document.documentElement.getHTML({ shadowRoots: roots })]];
}";

/// The module that knows 1 site of people.
#[derive(Clone)]
pub struct Module {
    /// The site's name on a screen.
    pub name: &'static str,
    /// The start of the site's addresses, with no slash at its end.
    pub origin: String,
    /// The path of the site's own list of the invites that wait for an answer.
    pub sent: &'static str,
    pub serve: Arc<dyn Fn(Request, ModuleEnd) -> BoxFuture<()> + Send + Sync>,
}

/// The module this build has.
#[cfg(feature = "linkedin")]
pub fn built_in() -> Option<Module> {
    Some(Module {
        name: findsyoujobs_linkedin::NAME,
        origin: findsyoujobs_linkedin::ORIGIN.to_owned(),
        sent: findsyoujobs_linkedin::SENT,
        serve: Arc::new(|request, end| Box::pin(findsyoujobs_linkedin::serve(request, end))),
    })
}

/// This build has no module.
#[cfg(not(feature = "linkedin"))]
pub fn built_in() -> Option<Module> {
    None
}

struct Browser<'r> {
    run: &'r OpCtx,
    ask_id: Option<String>,
    tab: Option<(Tab, Option<Watched>)>,
    is_committed: bool,
}

pub(super) async fn ask(
    run: &OpCtx,
    ask: Ask,
    ask_id: Option<String>,
) -> Result<Result<Found, Fault>, CoreError> {
    let module = module(&run.core)?;
    let mut browser = Browser {
        run,
        ask_id,
        tab: None,
        is_committed: false,
    };
    let request = Request {
        origin: module.origin.clone(),
        ask,
    };
    let (mut app, end) = channel();
    let serving = tokio::spawn((module.serve)(request, end));
    let ended = loop {
        let said = select! {
            biased;
            () = run.cancel.cancelled(), if !browser.is_committed => break Some(Err(Fault::Cancelled)),
            said = app.from_module.recv() => said,
        };
        match said {
            Some(FromModule::Browser(act)) => {
                let answer = browser.act(act).await?;
                if app.to_module.send(ToModule::Browser(answer)).await.is_err() {
                    break None;
                }
            }
            Some(FromModule::Progress { done, of }) => {
                run.progress(done as f32 / of.max(1) as f32, String::new());
            }
            Some(FromModule::Result(found)) => break Some(Ok(found)),
            Some(FromModule::Error(fault)) => break Some(Err(fault)),
            None => break None,
        }
    };
    drop(app);
    let served = serving.await;
    if let Some((tab, live)) = browser.tab {
        drop(live);
        if let Some(Err(fault)) = &ended
            && let Err(error) = keep_page(run, &tab, fault).await
        {
            eprintln!("the app kept no copy of the page that stopped the run: {error}");
        }
        tab.close().await?;
    }
    match (ended, served) {
        (Some(ended), Ok(())) => Ok(ended),
        (_, Err(panic)) => Err(CoreError::new(ErrorCode::RunPanicked, panic.to_string())),
        (None, Ok(())) => {
            let detail = format!("the {} module left with no answer", module.name);
            Err(CoreError::new(ErrorCode::RunPanicked, detail))
        }
    }
}

async fn keep_page(run: &OpCtx, tab: &Tab, fault: &Fault) -> Result<(), CoreError> {
    if !matches!(
        fault,
        Fault::WrongChat { .. }
            | Fault::PageChanged { .. }
            | Fault::TimedOut { .. }
            | Fault::LimitReached { .. }
            | Fault::Restricted { .. }
    ) {
        return Ok(());
    }
    let look = |page: Page| async move {
        let frames: Vec<(_, String)> = page.survey(WHOLE_PAGE).await?;
        Ok((frames, page.screenshot().await?, page.url()))
    };
    let (frames, picture, url) = tab.run(Deadline::PAGE_ACTION, look).await?;
    let mut text = format!("<!-- {url}\n{fault:?} -->\n");
    for (_, frame) in frames {
        text.push_str(&frame);
        text.push_str("\n<!-- the next frame -->\n");
    }
    let (folder, kind) = (run.core.data_dir.join(PAGES), run.kind);
    on_disk(move || {
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join(format!("{kind}.html")), text)?;
        std::fs::write(folder.join(format!("{kind}.png")), picture)
    })
    .await
}

pub(super) async fn forget_pages(ctx: &Ctx) -> Result<(), CoreError> {
    let folder = ctx.data_dir.join(PAGES);
    on_disk(move || match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        ended => ended,
    })
    .await
}

async fn on_disk(
    work: impl FnOnce() -> std::io::Result<()> + Send + 'static,
) -> Result<(), CoreError> {
    let refused = |detail: String| CoreError::new(ErrorCode::FileNotWritten, detail);
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| refused(error.to_string()))?
        .map_err(|error| refused(error.to_string()))
}

pub(super) fn module(ctx: &Ctx) -> Result<&Module, CoreError> {
    let module = ctx.people.as_ref();
    module.ok_or_else(|| CoreError::new(ErrorCode::PeopleOff, "this build knows no people site"))
}

pub(super) async fn budgets(ctx: &Ctx) -> Result<Vec<Budget>, CoreError> {
    let read = |db: &_| Ok((store::account(db)?, store::pauses(db)?));
    let (account, pauses) = ctx.store.read(read).await?;
    let usual = usual_budgets(ctx, limits::choices(&account)?).await?;
    limits::lowered(usual, &pauses, account.back_off, ctx.clock.now())
}

pub(super) async fn usual_budgets(ctx: &Ctx, choices: Choices) -> Result<Vec<Budget>, CoreError> {
    let module = module(ctx)?;
    let request = Request {
        origin: module.origin.clone(),
        ask: Ask::Budgets { choices },
    };
    let (mut app, end) = channel();
    let (said, ()) = tokio::join!(app.from_module.recv(), (module.serve)(request, end));
    let Some(FromModule::Result(Found::Budgets { budgets })) = said else {
        let detail = format!("the {} module names no budgets", module.name);
        return Err(CoreError::new(ErrorCode::RunPanicked, detail));
    };
    Ok(budgets)
}

type Counted = Result<Result<(), Broke>, CoreError>;

async fn counted(
    ctx: &Ctx,
    meters: Vec<Meter>,
    count: impl Fn(&Connection, &Desk, &[Budget], i64) -> Result<Counted, StoreError>
    + Clone
    + Send
    + 'static,
) -> Counted {
    loop {
        let account = ctx.store.read(store::account).await?;
        let choices = limits::choices(&account)?;
        let usual = usual_budgets(ctx, choices.clone()).await?;
        let (meters, count, now) = (meters.clone(), count.clone(), ctx.clock.now());
        let count = move |db: &Connection| {
            let desk = Desk::read(db, now)?;
            let budgets = match budgets_for(&desk, &choices, usual, now) {
                Ok(Some(budgets)) => budgets,
                Ok(None) => return Ok(None),
                Err(error) => return Ok(Some(Err(error))),
            };
            for meter in meters {
                match desk.allows(Work::Spend(meter), &budgets, now) {
                    Ok(()) => {}
                    Err(error) if error.code() == ErrorCode::PeoplePaused => {
                        return Ok(Some(Ok(Err(refused(meter.name())))));
                    }
                    Err(error) => return Ok(Some(Err(error))),
                }
            }
            count(db, &desk, &budgets, now).map(Some)
        };
        if let Some(counted) = ctx.store.write(count).await? {
            return counted;
        }
    }
}

pub(super) fn budgets_for(
    desk: &Desk,
    choices: &Choices,
    usual: Vec<Budget>,
    now: i64,
) -> Result<Option<Vec<Budget>>, CoreError> {
    let account = &desk.account;
    if limits::choices(account)? != *choices {
        return Ok(None);
    }
    limits::lowered(usual, &desk.pauses, account.back_off, now).map(Some)
}

impl Browser<'_> {
    async fn act(&mut self, act: Act) -> Result<Result<Value, Broke>, CoreError> {
        let done = match act {
            Act::Send {
                meters,
                find,
                path,
                rest_ms,
            } => return self.send(meters, find, path, rest_ms).await,
            Act::Unsent => return self.take_back().await,
            Act::Spend { meter } => return self.spend(meter).await,
            Act::Rest { ms } => {
                select! {
                    () = pace(Duration::from_millis(ms)) => {}
                    () = self.run.cancel.cancelled(), if !self.is_committed => {}
                }
                Ok(Value::Null)
            }
            Act::Open { url } => self.open(url).await,
            Act::Read { script } => self.read(script).await,
            Act::Await { script, who } => {
                let detail = called(&script);
                match self.wait(script, who).await {
                    Ok(None) => return Ok(Err(Broke::TimedOut { detail })),
                    Ok(Some(read)) => Ok(read),
                    Err(error) => Err(error),
                }
            }
            Act::Click { find, path } => self.click(find, path).await,
            Act::Type { find, keys } => {
                let detail = called(&find);
                match self.type_in(find, keys).await {
                    Err(BrowserError::Page(PageError::HeldBack)) => {
                        return Ok(Err(Broke::HeldBack { detail }));
                    }
                    typed => typed,
                }
            }
            Act::Wheel { turns } => self.wheel(turns).await,
        };
        Ok(done.map_err(broke))
    }

    async fn send(
        &mut self,
        meters: Vec<Meter>,
        find: String,
        path: Vec<Move>,
        rest_ms: u64,
    ) -> Result<Result<Value, Broke>, CoreError> {
        let Some(id) = self.ask_id.clone() else {
            return Ok(Err(refused("this request sends nothing")));
        };
        let (run, detail) = (self.run, called(&find));
        let tab = match self.tab().await {
            Ok(tab) => tab,
            Err(error) => return Ok(Err(broke(error))),
        };
        let mut marked = None;
        let may = async {
            marked = Some(mark_as_going_out(&run.core, id, meters, rest_ms).await);
            matches!(marked, Some(Ok(Ok(()))))
        };
        let (path, limit) = way(path);
        let click = |page: Page| async move {
            let node = only(&page, &find).await?;
            page.click_if(&node, &path, &find, may).await
        };
        let clicked = tab.run(limit, click).await;
        if let Some(marked) = marked {
            if let Err(broke) = marked? {
                return Ok(Err(broke));
            }
            self.is_committed = true;
        }
        match clicked {
            Err(BrowserError::Page(PageError::HeldBack)) => {
                Ok(self.take_back().await?.and(Err(Broke::HeldBack { detail })))
            }
            clicked => Ok(clicked.map(|_| Value::Null).map_err(broke)),
        }
    }

    async fn take_back(&mut self) -> Result<Result<Value, Broke>, CoreError> {
        let Some(id) = self.ask_id.clone().filter(|_| self.is_committed) else {
            return Ok(Err(refused("this run made no click that can send")));
        };
        let now = self.run.core.clock.now();
        let back = move |db: &_| {
            store::put_back(db, &id, now)?;
            let mut account = store::account(db)?;
            account.next_send_at = account.next_send_at.min(now);
            store::set_account(db, &account)
        };
        self.run.core.store.write(back).await?;
        self.is_committed = false;
        Ok(Ok(Value::Null))
    }

    async fn spend(&self, meter: Meter) -> Result<Result<Value, Broke>, CoreError> {
        let spend = move |db: &_, _: &_, _: &_, now| {
            store::spend(db, meter.name(), None, now)?;
            Ok(Ok(Ok(())))
        };
        let spent = counted(&self.run.core, vec![meter], spend).await?;
        Ok(spent.map(|()| Value::Null))
    }

    async fn tab(&mut self) -> Result<&Tab, BrowserError> {
        if self.tab.is_none() {
            let tab = self.run.core.browser.open(Jar::Profile).await?;
            self.tab = Some((tab, None));
        }
        let open = self.tab.as_ref().map(|(tab, _)| tab);
        open.ok_or(BrowserError::PageClosed)
    }

    async fn open(&mut self, url: String) -> Result<Value, BrowserError> {
        let go = |page: Page| async move { page.navigate(&url).await };
        let arrival = self.tab().await?.run(Deadline::PAGE_LOAD, go).await?;
        Ok(json!(Arrival {
            url: arrival.url,
            status: arrival.status,
        }))
    }

    async fn read(&mut self, script: String) -> Result<Value, BrowserError> {
        let read = |page: Page| async move {
            let read: Vec<(_, Value)> = page.survey(&script).await?;
            Ok(read.into_iter().map(|(_, value)| value).collect())
        };
        self.tab().await?.run(Deadline::PAGE_ACTION, read).await
    }

    async fn wait(&mut self, script: String, who: Who) -> Result<Option<Value>, BrowserError> {
        let clock = Arc::clone(&self.run.core.clock);
        match who {
            Who::Page => {
                let limit = Deadline::SITE_SHOWS;
                let wait = |page: Page| async move {
                    let read = clock.within(limit, page.wait_until(&script)).await;
                    read.ok().transpose()
                };
                self.tab().await?.run(limit.plus(SPARE), wait).await
            }
            Who::Candidate => {
                let limit = Deadline::SITE_SIGN_IN;
                let cancel = self.run.cancel.clone();
                let core = &self.run.core;
                self.tab().await?;
                let Some((tab, live)) = &mut self.tab else {
                    return Err(BrowserError::PageClosed);
                };
                let (tab, live) = (
                    &*tab,
                    &*live.get_or_insert_with(|| core.live.watch(None, tab.page())),
                );
                let over = async move {
                    if clock.within(limit, cancel.cancelled()).await.is_err() {
                        eprintln!("nobody signed in on the page of the people site in time");
                    }
                };
                let wait = |_| by_candidate(tab, live, &script, over);
                tab.run(limit.plus(SPARE), wait).await
            }
        }
    }

    async fn click(&mut self, find: String, path: Vec<Move>) -> Result<Value, BrowserError> {
        let (path, limit) = way(path);
        let click = |page: Page| async move {
            let node = only(&page, &find).await?;
            page.click_if(&node, &path, &find, async { true }).await
        };
        self.tab().await?.run(limit, click).await?;
        Ok(Value::Null)
    }

    async fn type_in(&mut self, find: String, keys: Vec<Stroke>) -> Result<Value, BrowserError> {
        let keys = keys.into_iter().map(|key| Keystroke {
            gap: Duration::from_millis(key.gap_ms),
            character: key.character,
        });
        let plan = TypingPlan {
            keys: keys.collect(),
            leave: Leave::Stay,
        };
        let limit = Deadline::PAGE_ACTION.plus(plan.duration() * 2);
        let write = |page: Page| async move {
            let node = only(&page, &find).await?;
            match page.type_if(&node, &plan, &find).await {
                Err(PageError::ValueChanged { read }) => Ok(read),
                typed => typed,
            }
        };
        Ok(json!(self.tab().await?.run(limit, write).await?))
    }

    async fn wheel(&mut self, turns: Vec<Turn>) -> Result<Value, BrowserError> {
        let turns = turns.into_iter().map(|turn| WheelTurn {
            gap: Duration::from_millis(turn.gap_ms),
            down: turn.down,
        });
        let turns: Vec<_> = turns.collect();
        let takes: Duration = turns.iter().map(|turn| turn.gap).sum();
        let limit = Deadline::PAGE_ACTION.plus(takes * 2);
        let turn = |page: Page| async move { page.wheel(&turns).await };
        self.tab().await?.run(limit, turn).await?;
        Ok(Value::Null)
    }
}

fn way(path: Vec<Move>) -> (MousePath, Deadline) {
    let steps = path.into_iter().map(|step| PathStep {
        gap: Duration::from_millis(step.gap_ms),
        along: step.along,
        aside: step.aside,
    });
    let path = MousePath(steps.collect());
    let limit = Deadline::PAGE_ACTION.plus(path.duration() * 2);
    (path, limit)
}

async fn mark_as_going_out(ctx: &Ctx, id: String, meters: Vec<Meter>, rest_ms: u64) -> Counted {
    let of = meters.clone();
    let mark = move |db: &Connection, desk: &Desk, budgets: &[Budget], now| {
        if !desk.asks_people() {
            let detail = "asking was turned off before the ask went out";
            return Ok(Err(CoreError::new(ErrorCode::PeopleOff, detail)));
        }
        let names: Vec<_> = of.iter().map(|meter| meter.name()).collect();
        if !store::sending(db, &id, &names, now)? {
            return Ok(Ok(Err(refused("the ask went out before, or was stopped"))));
        }
        if of.contains(&Meter::Notes)
            && let Some((most, 1)) = limits::notes_left(budgets, &desk.spends, now)
        {
            store::spent_notes(db, &id, most)?;
        }
        rest(db, rest_ms, now)?;
        Ok(Ok(Ok(())))
    };
    counted(ctx, meters, mark).await
}

pub(super) fn rest(db: &Connection, ms: u64, now: i64) -> Result<(), StoreError> {
    let until = now.saturating_add(i64::try_from(ms).unwrap_or(i64::MAX));
    let mut account = store::account(db)?;
    account.next_send_at = account.next_send_at.max(until);
    store::set_account(db, &account)
}

async fn only(page: &Page, find: &str) -> Result<Node, PageError> {
    let mut found: Vec<(_, Value)> = page.survey(find).await?;
    let selector = called(find);
    match (found.pop(), found.len()) {
        (Some((node, _)), 0) => Ok(node),
        (None, _) => Err(PageError::SelectorMissing { selector }),
        (Some(_), others) => Err(PageError::SelectorAmbiguous {
            selector,
            found: others + 1,
        }),
    }
}

fn called(script: &str) -> String {
    let call = script.rsplit("(verbs).").next().unwrap_or_default();
    match call.split_once("\", \"") {
        Some((with_the_first, _)) => format!("{with_the_first}\")"),
        None => call.to_owned(),
    }
}

fn refused(detail: &str) -> Broke {
    Broke::Refused {
        detail: detail.to_owned(),
    }
}

async fn by_candidate(
    tab: &Tab,
    live: &Watched,
    script: &str,
    over: impl Future<Output = ()>,
) -> Result<Option<Value>, PageError> {
    let page = tab.page();
    let hand_over = async |to: &Page| {
        to.take_control().await?;
        live.moved_to(to).await;
        Ok::<_, PageError>(())
    };
    let mut apart = None;
    let windows = async {
        loop {
            hand_over(page).await?;
            let window = apart.insert(page.opened().await?);
            hand_over(window).await?;
            window.closed().await;
            apart = None;
        }
    };
    let read = select! {
        read = page.wait_until(script) => read.map(Some),
        ended = windows => ended,
        () = over => Ok(None),
    };
    if let Some(window) = apart {
        window.close().await?;
    }
    read
}

fn broke(error: BrowserError) -> Broke {
    let detail = error.to_string();
    match error {
        BrowserError::Page(PageError::HttpStatus { status, .. }) => Broke::Status { status },
        BrowserError::Page(
            PageError::HeldBack
            | PageError::SelectorMissing { .. }
            | PageError::SelectorAmbiguous { .. }
            | PageError::NodeGone { .. }
            | PageError::TargetHidden
            | PageError::TargetDisabled
            | PageError::ClickBlocked { .. }
            | PageError::ClickNotReceived
            | PageError::WrongField { .. }
            | PageError::ValueChanged { .. },
        ) => Broke::NoTarget { detail },
        _ => Broke::Lost { detail },
    }
}
