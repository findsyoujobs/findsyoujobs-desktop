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
    /// Their look at the full form, where they asked for a pause before the press on Submit.
    Submit,
}

/// What each run that waits for the candidate wants now, by application.
#[derive(Default)]
pub struct Waits(Mutex<HashMap<String, RunWants>>);

impl Waits {
    fn open(&self) -> MutexGuard<'_, HashMap<String, RunWants>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the run of this application waits for the candidate to do.
    pub(crate) fn of(&self, application_id: &str) -> Option<RunWants> {
        self.open().get(application_id).copied()
    }
}

/// A run waits for the candidate until this drops. Each such wait of a run holds one.
pub(super) struct Waiting {
    ctx: Ctx,
    application_id: String,
}

impl Waiting {
    pub fn begin(ctx: &Ctx, application_id: &str, wants: RunWants) -> Self {
        ctx.waits.open().insert(application_id.to_owned(), wants);
        applications::changed(ctx);
        Self {
            ctx: ctx.clone(),
            application_id: application_id.to_owned(),
        }
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.ctx.waits.open().remove(&self.application_id);
        applications::changed(&self.ctx);
    }
}
