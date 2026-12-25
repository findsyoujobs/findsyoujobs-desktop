//! 1 call to a connected model, and its row in the ledger (`coding-agent/specs/03-llm.md`, R3.5).

use findsyoujobs_store::llm::{self as rows, Sent, Settled};
use findsyoujobs_store::new_id;
use tokio_util::sync::CancellationToken;

use super::prices::{Cost, cost};
use super::settings::{Target, routed};
use super::{Call, Progress, Provider, Reach, Reply, Request, Usage};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::runner::kinds::OpCtx;

/// Who asks a model: an action, or the run of an operation, which can be cancelled.
pub struct Caller<'a> {
    pub(super) ctx: &'a Ctx,
    operation_id: Option<&'a str>,
    cancel: CancellationToken,
}

impl<'a> From<&'a Ctx> for Caller<'a> {
    fn from(ctx: &'a Ctx) -> Self {
        Self {
            ctx,
            operation_id: None,
            cancel: CancellationToken::new(),
        }
    }
}

impl<'a> From<&'a OpCtx> for Caller<'a> {
    fn from(run: &'a OpCtx) -> Self {
        Self {
            ctx: &run.core,
            operation_id: Some(&run.id),
            cancel: run.cancel.clone(),
        }
    }
}

/// A complete answer, what it cost and how long it took.
pub(super) struct Answer {
    pub reply: Reply,
    pub cost: Cost,
    pub latency_ms: i64,
}

/// Asks the model that the candidate chose for this kind of work, and keeps the call in the ledger.
/// The cost in the reply is the ledger's. Every feature that needs a model calls this 1 function,
/// with its `&Ctx`, or with the `&OpCtx` of its run.
pub async fn complete<'a>(
    caller: impl Into<Caller<'a>>,
    request: &Request,
) -> Result<Reply, CoreError> {
    let caller = caller.into();
    let target = routed(caller.ctx, request.kind).await?;
    let mut answer = ask(&caller, &target, request).await?;
    answer.reply.usage.cost_usd = answer.cost.usd;
    Ok(answer.reply)
}

/// The row is on the disk before the request leaves, so a crash in between loses no call.
pub(super) async fn ask(
    caller: &Caller<'_>,
    target: &Target,
    request: &Request,
) -> Result<Answer, CoreError> {
    let ctx = caller.ctx;
    if caller.cancel.is_cancelled() {
        return Err(CoreError::new(
            ErrorCode::Cancelled,
            "the run was cancelled before its call",
        ));
    }
    let id = new_id();
    let sent = Sent {
        id: id.clone(),
        operation_id: caller.operation_id.map(str::to_owned),
        kind: request.kind.name().to_owned(),
        provider: target.provider.name().to_owned(),
        model: target.model.clone(),
        created_at: ctx.clock.now(),
    };
    ctx.store.write(move |db| rows::sent(db, &sent)).await?;

    let call = Call {
        provider: target.provider,
        engine: &target.engine,
        model: &target.model,
        key: target.key.as_ref().map(|key| key.expose()),
        request,
    };
    let mut reference = None;
    let began = ctx.clock.running();
    let ended = ctx
        .llm
        .run(call, &caller.cancel, |progress| {
            if let Progress::Reference(name) = progress {
                reference = Some(tokio::spawn(keep_reference(
                    ctx.clone(),
                    id.clone(),
                    name.to_owned(),
                )));
            }
        })
        .await;
    let latency_ms = ctx.clock.running() - began;
    if let Some(kept) = reference
        && let Err(error) = kept.await
    {
        eprintln!("the ledger did not keep the provider's id of call {id}: {error}");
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
    ctx.store
        .write(move |db| rows::settle(db, &id, &end))
        .await?;
    match ended {
        Ok(reply) => Ok(Answer {
            reply,
            cost,
            latency_ms,
        }),
        Err(failure) => Err(failure.error),
    }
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
