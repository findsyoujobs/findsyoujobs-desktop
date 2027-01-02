use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use findsyoujobs_store::ops::State;
use serde_json::Value;
use tokio::select;
use tokio::sync::OwnedSemaphorePermit;
use tokio_util::sync::CancellationToken;

use super::OperationId;
use crate::agent::turn;
use crate::dispatch::{BoxFuture, Ctx, json_call};
use crate::error::{CoreError, ErrorCode};
use crate::llm;
use crate::{apply, documents, mail, people, scan, scoring, titles};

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
        name: turn::KIND,
        priority: 0,
        network: true,
        retry: Retry::FromSurface("models.work.chat"),
        run: |ctx, input| json_call(ctx, input, turn::run),
    },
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
        name: apply::KIND,
        priority: 1,
        network: true,
        retry: Retry::FromSurface("nav.applications"),
        run: |ctx, input| json_call(ctx, input, apply::run),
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
    KindSpec {
        name: mail::CHECK,
        priority: 0,
        network: true,
        retry: Retry::FromSurface("settings.mailbox"),
        run: |ctx, input| json_call(ctx, input, mail::run_check),
    },
    KindSpec {
        name: mail::SORT,
        priority: 7,
        network: true,
        retry: Retry::FromSurface("settings.mailbox"),
        run: |ctx, input| json_call(ctx, input, mail::run_sort),
    },
    KindSpec {
        name: people::SIGN_IN,
        priority: 0,
        network: true,
        retry: Retry::FromSurface("nav.referrals"),
        run: |ctx, input| json_call(ctx, input, people::sign_in),
    },
    KindSpec {
        name: people::CHECK,
        priority: 0,
        network: true,
        retry: Retry::FromSurface("nav.referrals"),
        run: |ctx, input| json_call(ctx, input, people::check),
    },
    KindSpec {
        name: people::SEND,
        priority: 2,
        network: true,
        retry: Retry::FromSurface("nav.referrals"),
        run: |ctx, input| json_call(ctx, input, people::send),
    },
    KindSpec {
        name: people::READ,
        priority: 3,
        network: true,
        retry: Retry::FromSurface("nav.referrals"),
        run: |ctx, input| json_call(ctx, input, people::read),
    },
    KindSpec {
        name: people::FIND,
        priority: 3,
        network: true,
        retry: Retry::FromSurface("nav.referrals"),
        run: |ctx, input| json_call(ctx, input, people::find),
    },
    KindSpec {
        name: people::PITCH,
        priority: 2,
        network: true,
        retry: Retry::FromSurface("nav.referrals"),
        run: |ctx, input| json_call(ctx, input, people::pitch),
    },
    KindSpec {
        name: people::REPLY,
        priority: 2,
        network: true,
        retry: Retry::FromSurface("nav.referrals"),
        run: |ctx, input| json_call(ctx, input, people::label),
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
    pub(super) parking: Parking,
    pub(super) place: Weak<Place>,
    pub core: Ctx,
}

/// Where a run with a form stands. 1 run at a time works on its own.
#[derive(Default)]
enum Turn {
    /// It works as soon as no other run does.
    #[default]
    Next,
    Works {
        _turn: OwnedSemaphorePermit,
    },
    /// It waits for the candidate, so that another form can begin.
    Aside,
}

/// The [`Turn`] of 1 run. The loop that starts the runs owns it, so it ends with the run, even if a task that the
/// run left behind goes on.
#[derive(Default)]
pub(super) struct Place(Mutex<Turn>);

impl Place {
    fn set(&self, turn: Turn) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = turn;
    }

    pub fn is_aside(&self) -> bool {
        let turn = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        matches!(*turn, Turn::Aside)
    }
}

/// Where a run says which hold it met.
#[derive(Clone, Default)]
pub(super) struct Parking {
    hold_id: Arc<OnceLock<String>>,
    is_set: CancellationToken,
}

impl Parking {
    /// The hold that the run met. It does not end while the run meets none.
    pub async fn hold(&self) -> String {
        self.is_set.cancelled().await;
        self.hold_id.get().cloned().unwrap_or_default()
    }
}

impl OpCtx {
    /// Makes the run wait for the end of a hold. The runner drops the run, frees its lane and starts
    /// it again from its input later, so this ends only when the user cancels the run.
    pub(crate) async fn park(&self, hold_id: &str) -> CoreError {
        self.parking.hold_id.get_or_init(|| hold_id.to_owned());
        self.parking.is_set.cancel();
        self.cancel.cancelled().await;
        CoreError::new(ErrorCode::Cancelled, "the run was cancelled")
    }

    /// Lets the next form go on while this run waits. The run does not write in its own form until [`OpCtx::works`].
    pub(crate) fn steps_aside(&self) {
        self.stands(Turn::Aside);
        self.core.runner.news.wake.notify_one();
    }

    /// Ends once it is this run's turn to work on its form. Each run that waited longer goes first.
    pub(crate) async fn works(&self) -> Result<(), CoreError> {
        self.stands(Turn::Next);
        let turn = select! {
            biased;
            () = self.cancel.cancelled() => None,
            turn = Arc::clone(&self.core.runner.forms).acquire_owned() => turn.ok(),
        };
        let cancelled = || CoreError::new(ErrorCode::Cancelled, "the run was cancelled");
        let turn = turn.ok_or_else(cancelled)?;
        self.stands(Turn::Works { _turn: turn });
        Ok(())
    }

    fn stands(&self, turn: Turn) {
        if let Some(place) = self.place.upgrade() {
            place.set(turn);
        }
    }

    /// Tells the window how far the run is, from 0 to 1, and what it does now. Nothing is stored,
    /// and a call after the run's end does nothing.
    pub fn progress(&self, done: f32, note: impl Into<String>) {
        self.core
            .runner
            .news
            .progress(&self.id, self.kind, done, note.into());
    }

    /// Tells the window that the work of a cancelled run is over now, so its record has changed.
    pub(crate) fn ended_late(&self) {
        let news = &self.core.runner.news;
        news.changed(&self.id, self.kind, State::Cancelled, None, None);
    }
}

#[cfg(test)]
#[cfg(unix)]
mod alone_test;
