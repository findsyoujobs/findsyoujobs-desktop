//! The runs that wait for the candidate while the page of their form is open
//! (`coding-agent/specs/08-tracker.md`, R8.23).

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;

use crate::applications;
use crate::dispatch::Ctx;

/// What a run wants from the candidate before it goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RunWants {
    Captcha,
    /// The code that the site mailed, when the app can't read it in a mailbox.
    EmailCode,
    /// The press on Submit, which the app leaves to a candidate who may have sent the form.
    Submit,
    /// Their look at the full form, where they asked for a pause before the press on Submit.
    Look,
}

/// Where the last wait of a run stands.
#[derive(Clone, Copy, Default)]
pub(crate) struct Wait {
    /// `None` once it ended.
    pub wants: Option<RunWants>,
    pub ended_at: i64,
}

/// The last wait of each run that waited for the candidate since the app started, by application.
#[derive(Default)]
pub struct Waits(Mutex<HashMap<String, Wait>>);

impl Waits {
    fn open(&self) -> MutexGuard<'_, HashMap<String, Wait>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the run of this application waits for the candidate to do, or when it last did.
    pub(crate) fn of(&self, application_id: &str) -> Wait {
        self.open().get(application_id).copied().unwrap_or_default()
    }
}

/// A run waits for the candidate until this drops. Each such wait of a run holds one.
pub(super) struct Waiting {
    ctx: Ctx,
    application_id: String,
}

impl Waiting {
    pub fn begin(ctx: &Ctx, application_id: &str, wants: RunWants) -> Self {
        let mut waits = ctx.waits.open();
        waits.entry(application_id.to_owned()).or_default().wants = Some(wants);
        drop(waits);
        applications::changed(ctx);
        Self {
            ctx: ctx.clone(),
            application_id: application_id.to_owned(),
        }
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        if let Some(wait) = self.ctx.waits.open().get_mut(&self.application_id) {
            wait.wants = None;
            wait.ended_at = self.ctx.clock.now();
        }
        applications::changed(&self.ctx);
    }
}
