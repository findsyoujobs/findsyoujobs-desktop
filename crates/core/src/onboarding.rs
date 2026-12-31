//! Which step of onboarding the user is at (`coding-agent/specs/04-onboarding.md`).

use std::fmt;

use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{Connection, StoreError, onboarding, prefs, resume};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::scan;
use crate::scoring::no_resume;
use crate::settings::known;

/// A step of onboarding, in the order the user meets them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// The app's language and the user's country.
    Language,
    /// The AI model.
    Model,
    /// The user's resume.
    Resume,
    /// What the user looks for.
    Wanted,
    /// The Google Chrome that the app fills forms with.
    Chrome,
    /// The mailbox of the job search, which the user may skip.
    Mailbox,
    /// The user finished, and sees onboarding no more.
    Done,
}

impl fmt::Display for Step {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl Step {
    fn next(self) -> Self {
        match self {
            Self::Language => Self::Model,
            Self::Model => Self::Resume,
            Self::Resume => Self::Wanted,
            Self::Wanted => Self::Chrome,
            Self::Chrome => Self::Mailbox,
            Self::Mailbox | Self::Done => Self::Done,
        }
    }
}

/// The step the user is at: the output of `onboarding.state` and `onboarding.complete`, and the input
/// of `onboarding.complete`.
#[derive(Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct At {
    pub step: Step,
}

pub async fn state(ctx: Ctx, _input: NoInput) -> Result<At, CoreError> {
    let step = ctx.store.read(onboarding::step).await?;
    Ok(At {
        step: known("step", &step)?,
    })
}

/// Ends onboarding in the write that queues the first scan, so a crash leaves both or none, and a
/// second press of the `last` step queues no second scan.
fn finish(db: &Connection, last: Step) -> Result<bool, StoreError> {
    let is_first = onboarding::step(db)? == last.to_string();
    if is_first {
        onboarding::set_step(db, &Step::Done.to_string())?;
    }
    Ok(is_first)
}

/// Completes the step the user is at. The last one starts the first scan. One they completed before
/// stays complete, and one they have not reached is refused.
pub async fn complete(ctx: Ctx, At { step }: At) -> Result<At, CoreError> {
    let read = |db: &_| {
        let has_resume = resume::get(db)?.is_some();
        Ok((onboarding::step(db)?, has_resume, prefs::get(db)?.titles))
    };
    let (at, has_resume, titles) = ctx.store.read(read).await?;
    let at: Step = known("step", &at)?;
    if step > at || step == Step::Done {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            format!("the user is at the step {at}, so {step} is not complete"),
        ));
    }
    if step < at {
        return Ok(At { step: at });
    }
    if step == Step::Resume && !has_resume {
        return Err(no_resume());
    }
    if step == Step::Wanted && titles == json!([]) {
        return Err(no_title());
    }
    let next = step.next();
    if next == Step::Done {
        let finish = move |db: &Connection, _scan: &str| finish(db, step);
        ctx.runner
            .submit_if(scan::KIND, RequestedBy::User, json!({}), finish)
            .await?;
        return Ok(At { step: next });
    }
    ctx.store
        .write(move |db| onboarding::set_step(db, &next.to_string()))
        .await?;
    Ok(At { step: next })
}

pub(crate) fn no_title() -> CoreError {
    CoreError::new(ErrorCode::NoTitle, "a search needs at least 1 job title")
}
