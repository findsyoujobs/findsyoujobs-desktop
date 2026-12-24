use serde_json::Value;

use super::OperationId;
use crate::dispatch::{BoxFuture, Ctx};
use crate::error::CoreError;

/// The work of a kind, from an operation's input to its result.
pub type Run = fn(OpCtx, Value) -> BoxFuture<Result<Value, CoreError>>;

/// 1 kind of long work, such as a scan or an export.
pub struct KindSpec {
    pub name: &'static str,
    /// The lowest number starts first.
    pub priority: u8,
    /// Whether its runs need the network, so they wait for it after the computer wakes.
    pub network: bool,
    /// [`crate::dispatch::json_call`] wraps a typed function as one.
    pub run: Run,
}

/// Every kind the app can run. Step 2's P2.6 adds the first, `maintenance`.
pub static KINDS: &[KindSpec] = &[];

/// What a run knows and holds.
#[derive(Clone)]
pub struct OpCtx {
    pub id: OperationId,
    pub kind: &'static str,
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
