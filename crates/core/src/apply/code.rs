//! The code that a site mails to the candidate before it takes their form. The page stays open while
//! the app waits for it (`coding-agent/specs/ui.md`, section 4.8).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use findsyoujobs_store::apply::Status;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use super::fill::{Filler, Stop};
use super::{ApplicationForm, get};
use crate::applications::ApplicationInput;
use crate::clock::Deadline;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// A code that a form waits for. A time is in milliseconds since 1970, UTC.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct CodeWanted {
    /// The address that the site mailed it to.
    pub sent_to: String,
    /// How many characters it has.
    pub length: u32,
    /// What the page says of the code that it did not take, or null before the first one.
    pub refused: Option<String>,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub asked_at: i64,
    /// When the app stops waiting and closes the page.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub gives_up_at: i64,
}

/// The input of `apply.code`. It has no `Debug`, because it holds the code.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TypedCode {
    /// The application whose form waits for the code.
    pub id: String,
    pub code: String,
}

struct Open {
    wanted: CodeWanted,
    typed: oneshot::Sender<String>,
}

/// The codes that forms wait for, by application. The app keeps none of them on the disk.
#[derive(Default)]
pub struct Codes(Mutex<HashMap<String, Open>>);

/// Keeps a question for a code open. When it drops, nobody can answer it any more.
struct Asked {
    codes: Arc<Codes>,
    application_id: String,
}

impl Drop for Asked {
    fn drop(&mut self) {
        self.codes.open().remove(&self.application_id);
    }
}

impl Codes {
    fn open(&self) -> MutexGuard<'_, HashMap<String, Open>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The code that the form of this application waits for now.
    pub fn wanted(&self, application_id: &str) -> Option<CodeWanted> {
        let open = self.open();
        open.get(application_id).map(|open| open.wanted.clone())
    }

    fn ask(
        self: &Arc<Self>,
        application_id: String,
        wanted: CodeWanted,
    ) -> (Asked, oneshot::Receiver<String>) {
        let (typed, answer) = oneshot::channel();
        self.open()
            .insert(application_id.clone(), Open { wanted, typed });
        let asked = Asked {
            codes: Arc::clone(self),
            application_id,
        };
        (asked, answer)
    }

    /// Hands the code to the run that waits for it.
    fn answer(&self, application_id: &str, typed: &str) -> Result<(), CoreError> {
        let refused = |detail: String| Err(CoreError::new(ErrorCode::InvalidInput, detail));
        let code: String = typed.split_whitespace().collect();
        let mut open = self.open();
        let Some(waits) = open.get(application_id) else {
            return refused(format!(
                "the application {application_id} waits for no code"
            ));
        };
        let (count, length) = (code.chars().count(), waits.wanted.length);
        if u32::try_from(count) != Ok(length) {
            return refused(format!("the code has {length} characters, not {count}"));
        }
        let heard = open
            .remove(application_id)
            .map(|open| open.typed.send(code));
        match heard {
            Some(Ok(())) => Ok(()),
            _ => refused(format!("the run of {application_id} has ended")),
        }
    }
}

/// What a run knows of the code that its form waits for.
pub struct CodeStep {
    pub application_id: String,
    /// The address on the form.
    pub sent_to: String,
    /// How many characters the page takes.
    pub length: usize,
    /// What the page says of the code before.
    pub refused: Option<String>,
}

/// Asks the candidate for the code that the site mailed. `told` hears that the app waits for it.
pub async fn wait_for_code(
    ctx: &Ctx,
    step: CodeStep,
    told: impl FnOnce(),
) -> Result<String, CoreError> {
    let limit = Deadline::CODE_TYPED;
    let now = ctx.clock.now();
    let wanted = CodeWanted {
        sent_to: step.sent_to,
        length: u32::try_from(step.length).unwrap_or(u32::MAX),
        refused: step.refused,
        asked_at: now,
        gives_up_at: limit.after(now),
    };
    let (_asked, typed) = ctx.codes.ask(step.application_id, wanted);
    told();
    let late = |_| CoreError::new(ErrorCode::EmailCodeNeeded, "nobody typed the code in time");
    let lost = |_| CoreError::new(ErrorCode::RunPanicked, "the wait for the code broke off");
    let typed = ctx.clock.within(limit, typed).await;
    typed.map_err(late)?.map_err(lost)
}

/// Gets the code that the page wants, and types it there. No model sees it.
pub(super) async fn enter(filler: &Filler, refused: Option<String>) -> Result<(), Stop> {
    let length = filler.sheet.code_boxes().await?.len();
    let step = CodeStep {
        application_id: filler.application_id.clone(),
        sent_to: filler.me.facts.email.clone(),
        length,
        refused,
    };
    let told = || filler.run.progress(0.9, "code");
    let code = wait_for_code(&filler.run.core, step, told).await;
    let code = code.map_err(|error| Stop::new(Status::Blocked, error.code(), error.detail()))?;
    let boxes = filler.sheet.code_boxes().await?;
    if boxes.len() != length {
        let detail = "the page took its boxes for the code away";
        return Err(Stop::new(Status::Failed, ErrorCode::FormStuck, detail));
    }
    for (spot, character) in boxes.iter().zip(code.chars()) {
        filler.sheet.type_code(spot, character).await?;
    }
    Ok(())
}

/// Gives a form that waits the code its site mailed. The run types it and sends the form.
pub async fn answer(ctx: Ctx, input: TypedCode) -> Result<ApplicationForm, CoreError> {
    ctx.codes.answer(&input.id, &input.code)?;
    get(ctx, ApplicationInput { id: input.id }).await
}
