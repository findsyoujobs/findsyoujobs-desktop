//! 1 call to a connected model, and its row in the ledger (`coding-agent/specs/03-llm.md`, R3.5).

use std::time::Duration;

use findsyoujobs_store::holds::Hold;
use findsyoujobs_store::llm::{self as rows, Sent, Settled};
use findsyoujobs_store::ops::{Moved, State};
use findsyoujobs_store::{DueAt, new_id, settings};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use super::gate::{self, Asker, Gate, LONGEST_ASKED, MOST_ATTEMPTS, Next};
use super::prices::{Cost, at_most, cost};
use super::settings::{Target, routed};
use super::subscriptions::on_a_plan;
use super::{
    Call, CallPrice, Engine, Progress, Provider, Reach, Reply, Request, Role, Usage, holds,
};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::runner::kinds::OpCtx;
use crate::settings::stored;

/// Who asks a model: an action that the user pressed, or the run of an operation.
pub struct Caller<'a> {
    pub(super) ctx: &'a Ctx,
    run: Option<&'a OpCtx>,
    cancel: CancellationToken,
    agreed: Option<&'a CallPrice>,
}

impl<'a> From<&'a Ctx> for Caller<'a> {
    fn from(ctx: &'a Ctx) -> Self {
        Self {
            ctx,
            run: None,
            cancel: CancellationToken::new(),
            agreed: None,
        }
    }
}

impl<'a> From<&'a OpCtx> for Caller<'a> {
    fn from(run: &'a OpCtx) -> Self {
        Self {
            ctx: &run.core,
            run: Some(run),
            cancel: run.cancel.clone(),
            agreed: None,
        }
    }
}

impl<'a> Caller<'a> {
    /// Fails with `provider_changed` if the work went to another provider or model than the user agreed to.
    pub(crate) fn at(self, agreed: &'a CallPrice) -> Self {
        Self {
            agreed: Some(agreed),
            ..self
        }
    }

    fn asker(&self) -> Asker {
        self.run
            .map_or(Asker::Press, |run| Asker::Run(run.id.clone()))
    }

    /// Waits for `due`, or fails when the user cancels first.
    async fn wait(&self, due: DueAt) -> Result<(), CoreError> {
        tokio::select! {
            biased;
            () = self.cancel.cancelled() => Err(cancelled()),
            () = self.ctx.clock.until(due) => Ok(()),
        }
    }

    /// Stops at a hold. A run leaves its lane and starts again from its input once the hold ends, so
    /// this returns only when the run is cancelled. The user waits a short hold out, and `why` says
    /// why nothing came of a longer one.
    async fn wait_out(&self, hold: &Hold, why: CoreError) -> Result<(), CoreError> {
        if let Some(run) = self.run {
            return Err(run.park(&hold.id).await);
        }
        match hold.due() {
            Some(due) if gate::is_short(hold, self.ctx.clock.now()) => self.wait(due).await,
            _ => Err(why),
        }
    }
}

fn cancelled() -> CoreError {
    CoreError::new(ErrorCode::Cancelled, "the run was cancelled")
}

/// A complete answer, what it cost and how long it took.
pub(super) struct Answer {
    pub reply: Reply,
    pub cost: Cost,
    pub latency_ms: i64,
}

/// How 1 call ended.
enum Ended {
    Answered(Answer),
    /// The hold that stopped it before it left.
    Stopped(Box<Hold>),
    Failed(CoreError, Next),
}

/// Asks the model that the candidate chose for this kind of work, and keeps each call in the ledger.
/// The cost in the reply is the ledger's. Every feature that needs a model calls this 1 function,
/// with its `&Ctx`, or with the `&OpCtx` of its run.
///
/// It retries a call that may work the next time, up to 3 calls in all. While the provider can't
/// serve, or once the app reached a spend limit, a run waits here and holds no lane. A run that
/// starts again after that gets each answer it already has from the ledger, with no call.
pub async fn complete<'a>(
    caller: impl Into<Caller<'a>>,
    request: &Request,
) -> Result<Reply, CoreError> {
    let caller = caller.into();
    let target = routed(caller.ctx, request.kind).await?;
    let asker = caller.asker();
    if let Some(run) = caller.run
        && let Some(reply) = kept_answer(run, request).await?
    {
        return Ok(reply);
    }
    let now = (target.provider.name(), &target.model);
    if let Some(agreed) = caller.agreed
        && (agreed.provider.as_str(), &agreed.model) != now
    {
        let detail = format!("the work went from {} to {now:?}", agreed.model);
        return Err(CoreError::new(ErrorCode::ProviderChanged, detail));
    }
    let mut attempt = 1;
    let mut failed = None;
    loop {
        match call(&caller, &asker, &target, request, attempt).await? {
            Ended::Answered(mut answer) => {
                answer.reply.usage.cost_usd = answer.cost.usd;
                return Ok(answer.reply);
            }
            Ended::Stopped(hold) => {
                let why = CoreError::new(holds::code_of(hold.reason), hold.detail.clone());
                caller.wait_out(&hold, why).await?;
                continue;
            }
            Ended::Failed(error, Next::Fail) => {
                let first = failed.filter(|_| error.code() == ErrorCode::PriceReached);
                return Err(first.unwrap_or(error));
            }
            Ended::Failed(error, Next::Retry(due)) => {
                failed = Some(error);
                caller.wait(due).await?;
            }
            Ended::Failed(error, Next::Held(_))
                if caller.run.is_none() && attempt == MOST_ATTEMPTS =>
            {
                return Err(error);
            }
            Ended::Failed(error, Next::Held(hold)) => caller.wait_out(&hold, error).await?,
        }
        attempt += 1;
    }
}

async fn kept_answer(run: &OpCtx, request: &Request) -> Result<Option<Reply>, CoreError> {
    let (id, hash) = (run.id.clone(), hash(request));
    let read = move |db: &_| rows::answer_to(db, &id, &hash);
    let kept = run.core.store.read(read).await?;
    kept.map(|answer| stored("answer", answer)).transpose()
}

/// The same for the same words to a model, and for no others.
fn hash(request: &Request) -> String {
    let messages = request.messages.iter();
    let messages: Vec<_> = messages
        .map(|message| (message.role == Role::User, &message.text))
        .collect();
    let words = json!([
        request.kind.name(),
        request.system,
        messages,
        request.max_tokens
    ]);
    let digest = Sha256::digest(words.to_string());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Tests a provider: 1 call that no limit stops, and no hold but that of a plan that is known to be used up.
/// An answer ends the provider's holds.
pub(super) async fn try_once(
    run: &OpCtx,
    target: &Target,
    request: &Request,
) -> Result<Answer, CoreError> {
    match call(&Caller::from(run), &Asker::Test, target, request, 1).await? {
        Ended::Answered(answer) => Ok(answer),
        Ended::Failed(error, _) => Err(error),
        Ended::Stopped(hold) => Err(CoreError::new(holds::code_of(hold.reason), hold.detail)),
    }
}

/// The row is on the disk before the request leaves, so a crash in between loses no call. A plan that does
/// not cover the call gets no request and no row. That check starts the tool of the plan, so it runs only for
/// a call that has its turn and that no hold stops.
async fn call(
    caller: &Caller<'_>,
    asker: &Asker,
    target: &Target,
    request: &Request,
    attempt: u8,
) -> Result<Ended, CoreError> {
    let ctx = caller.ctx;
    let _turn = match &target.engine {
        Engine::Http(_) => None,
        Engine::Command(tool) => tokio::select! {
            biased;
            () = caller.cancel.cancelled() => return Err(cancelled()),
            turn = tool.turn() => Some(turn?),
        },
    };
    let (provider, kind) = (target.provider, request.kind);
    let mut sent = Sent {
        id: new_id(),
        operation_id: caller.run.map(|run| run.id.clone()),
        kind: request.kind.name().to_owned(),
        provider: target.provider.name().to_owned(),
        model: target.model.clone(),
        attempt,
        created_at: ctx.clock.now(),
    };
    let mut may_pay_extra = false;
    if let Engine::Command(tool) = &target.engine {
        let looking = asker.clone();
        let look = move |db: &_| {
            let stopped = gate::stopped(db, &looking, provider, kind, &sent)?;
            Ok((stopped, settings::get(db)?.extra_usage_allowed, sent))
        };
        let (stopped, is_allowed, looked) = ctx.store.write(look).await?;
        may_pay_extra = is_allowed;
        if let Some(hold) = stopped {
            return Ok(Ended::Stopped(hold));
        }
        tokio::select! {
            biased;
            () = caller.cancel.cancelled() => return Err(cancelled()),
            covered = on_a_plan(&ctx.clock, tool) => covered?,
        }
        sent = looked;
        sent.created_at = ctx.clock.now();
    }
    if caller.cancel.is_cancelled() {
        return Err(cancelled());
    }
    let (id, entering) = (sent.id.clone(), asker.clone());
    let next_usd = at_most(provider.name(), &target.model, request, 0);
    let enter = move |db: &_| {
        let gate = gate::enter(db, &entering, provider, kind, &sent, next_usd)?;
        Ok((gate, sent))
    };
    let (tried, sent) = match ctx.store.write(enter).await? {
        (Gate::Open(tried), sent) => (tried, sent),
        (Gate::Held(hold), _) => return Ok(Ended::Stopped(hold)),
        (Gate::Spent, _) => {
            let error = CoreError::new(ErrorCode::PriceReached, "it could pass the price");
            return Ok(Ended::Failed(error, Next::Fail));
        }
    };

    let call = Call {
        provider: target.provider,
        engine: &target.engine,
        model: &target.model,
        key: target.key.as_ref().map(|key| key.expose()),
        may_pay_extra,
        request,
    };
    let mut notes = Vec::new();
    let began = ctx.clock.running();
    let ended = ctx
        .llm
        .run(call, &caller.cancel, |progress| match progress {
            Progress::Reference(name) => {
                let kept = keep_reference(ctx.clone(), id.clone(), name.to_owned());
                notes.push(tokio::spawn(kept));
            }
            Progress::PaysExtra(resets_in) => {
                let run = caller.run.map(running);
                let kept = keep_pays_extra(ctx.clone(), id.clone(), resets_in, run);
                notes.push(tokio::spawn(kept));
            }
            Progress::Text(_) => {}
        })
        .await;
    let latency_ms = ctx.clock.running() - began;
    for kept in notes {
        if let Err(error) = kept.await {
            eprintln!("the ledger did not keep what the provider said of call {id}: {error}");
        }
    }

    let (state, error, usage, reach) = match &ended {
        Ok(reply) => ("ok", None, reply.usage, Reach::Whole),
        Err(failure) => {
            let code = failure.error.code();
            let state = match code {
                ErrorCode::Cancelled => "cancelled",
                _ => "failed",
            };
            (state, Some(code), failure.usage, failure.reach)
        }
    };
    let cost = cost(
        target.provider,
        target.own_address,
        &target.model,
        &usage,
        reach,
    );
    let end = Settled {
        state: state.to_owned(),
        error_code: error.map(|code| code.to_string()),
        latency_ms: Some(latency_ms),
        ..settled(&usage, cost)
    };
    let failure = ended.as_ref().err().cloned();
    let answer = match (&ended, asker) {
        (Ok(reply), Asker::Run(_)) => {
            let mut reply = reply.clone();
            reply.usage.cost_usd = cost.usd;
            Some((hash(request), json!(reply)))
        }
        _ => None,
    };
    let (now, asker) = (ctx.clock.now(), asker.clone());
    let settle = move |db: &_| {
        rows::settle(db, &sent.id, &end)?;
        if let Some((hash, answer)) = &answer {
            rows::save_answer(db, &sent.id, hash, answer)?;
        }
        match failure {
            None => Ok((Next::Fail, gate::answered(db, &tried, now)?)),
            Some(failure)
                if matches!(asker, Asker::Test)
                    && failure.error.code() != ErrorCode::ExtraUsageOff =>
            {
                Ok((Next::Fail, Vec::new()))
            }
            Some(failure) => gate::failed(db, &asker, &sent, &tried, &failure, now),
        }
    };
    let next = ctx.runner.moving(settle).await?;
    Ok(match ended {
        Ok(reply) => Ended::Answered(Answer {
            reply,
            cost,
            latency_ms,
        }),
        Err(failure) => Ended::Failed(failure.error, next),
    })
}

async fn keep_reference(ctx: Ctx, id: String, reference: String) {
    let call = id.clone();
    let kept = ctx
        .store
        .write(move |db| rows::set_reference(db, &id, &reference))
        .await;
    if let Err(error) = kept {
        eprintln!("the ledger did not keep the provider's id of call {call}: {error}");
    }
}

fn running(run: &OpCtx) -> Moved {
    Moved {
        id: run.id.clone(),
        kind: run.kind.to_owned(),
        state: State::Running,
    }
}

/// Keeps that a call costs money, and tells the window of its run, so the screen says it at once.
async fn keep_pays_extra(ctx: Ctx, id: String, resets_in: Option<Duration>, run: Option<Moved>) {
    let call = id.clone();
    let (now, resets_in) = (
        ctx.clock.now(),
        resets_in.map(|wait| wait.min(LONGEST_ASKED)),
    );
    let keep = move |db: &_| {
        rows::set_pays_extra(db, &id, now, resets_in)?;
        Ok(((), run.into_iter().collect()))
    };
    if let Err(error) = ctx.runner.moving(keep).await {
        eprintln!("the ledger did not keep that call {call} costs money: {error}");
    }
}

/// The end of a call to `provider` that an earlier app left without one.
pub(crate) fn interrupted(provider: &str) -> Settled {
    let usage = Usage::default();
    let cost = Provider::named(provider).map_or(Cost::UNKNOWN, |provider| {
        cost(provider, false, "", &usage, Reach::BrokeOff)
    });
    settled(&usage, cost)
}

fn settled(usage: &Usage, cost: Cost) -> Settled {
    let count = |tokens: Option<u64>| tokens.and_then(|tokens| i64::try_from(tokens).ok());
    Settled {
        state: "interrupted".to_owned(),
        error_code: None,
        tokens_in: count(usage.tokens_in),
        tokens_out: count(usage.tokens_out),
        tokens_cache_read: count(usage.tokens_cache_read),
        tokens_cache_write: count(usage.tokens_cache_write),
        cost_usd: cost.usd,
        cost_source: cost.source.name().to_owned(),
        latency_ms: None,
    }
}
