use serde_json::Value;
use tokio_util::sync::CancellationToken;

use super::OperationId;
use crate::dispatch::{BoxFuture, Ctx, json_call};
use crate::error::CoreError;
use crate::llm;
use crate::{documents, scan, scoring, titles};

/// The work of a kind, from an operation's input to its result.
pub type Run = fn(OpCtx, Value) -> BoxFuture<Result<Value, CoreError>>;

/// 1 kind of long work, such as a scan or an export.
pub struct KindSpec {
    pub name: &'static str,
    /// The lowest number starts first.
    pub priority: u8,
    /// Whether its runs need the network, so they wait for it after the computer wakes.
    pub network: bool,
    pub retry: Retry,
    /// [`crate::dispatch::json_call`] wraps a typed function as one.
    pub run: Run,
}

/// Where an operation of a kind can be retried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retry {
    /// Anywhere, from the same input.
    Generic,
    /// Only on its own screen, which this key of the app's words names.
    FromSurface(&'static str),
}

/// Every kind the app can run.
pub static KINDS: &[KindSpec] = &[
    KindSpec {
        name: scan::KIND,
        priority: 9,
        network: true,
        retry: Retry::Generic,
        run: |ctx, input| json_call(ctx, input, scan::scan),
    },
    KindSpec {
        name: scoring::KIND,
        priority: 8,
        network: true,
        retry: Retry::FromSurface("nav.discover"),
        run: |ctx, input| json_call(ctx, input, scoring::run_one),
    },
    KindSpec {
        name: documents::KIND,
        priority: 1,
        network: true,
        retry: Retry::FromSurface("nav.applications"),
        run: |ctx, input| json_call(ctx, input, documents::run),
    },
    KindSpec {
        name: "llm_test",
        priority: 0,
        network: true,
        retry: Retry::FromSurface("settings.models"),
        run: |ctx, input| json_call(ctx, input, llm::settings::run_test),
    },
    KindSpec {
        name: titles::KIND,
        priority: 0,
        network: true,
        retry: Retry::FromSurface("settings.wanted"),
        run: |ctx, input| json_call(ctx, input, titles::run),
    },
];

/// What a run knows and holds.
#[derive(Clone)]
pub struct OpCtx {
    pub id: OperationId,
    pub kind: &'static str,
    /// The candidate stopped the run. Each wait of a run also waits on it, because the runner drops
    /// a run that goes on for 2 s after it.
    pub cancel: CancellationToken,
    pub core: Ctx,
}

impl OpCtx {
    /// Tells the window how far the run is, from 0 to 1, and what it does now. Nothing is stored,
    /// and a call after the run's end does nothing.
    pub fn progress(&self, done: f32, note: impl Into<String>) {
        self.core
            .runner
            .news
            .progress(&self.id, self.kind, done, note.into());
    }
}
