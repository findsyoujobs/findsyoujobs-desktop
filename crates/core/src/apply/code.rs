//! The code that a site mails to the candidate before it takes their form. The app reads it in the
//! connected mailbox, or asks the candidate for it, and the page stays open meanwhile
//! (`coding-agent/specs/ui.md`, section 4.8).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use findsyoujobs_store::apply::Status;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot::{self, error::RecvError};

use super::fill::{Filler, Stop};
use super::form::Sheet;
use super::waits::{RunWants, Waiting};
use super::{ApplicationForm, get};
use crate::app::NoInput;
use crate::applications::ApplicationInput;
use crate::browser::BrowserError;
use crate::clock::Deadline;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::mail::{self, MailboxStatus};

/// What the connected mailbox does for a code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CodeMailbox {
    /// The app may read no mailbox.
    Off,
    /// The app looks for the code there now.
    Reading,
    /// The mailbox gave no code that the page took, so the app asks the candidate.
    Passed,
}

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
    pub mailbox: CodeMailbox,
    /// Why the mailbox gave no code, or null when nothing went wrong there.
    pub mail_error: Option<ErrorCode>,
    /// When the app last sent the form, or last gave the page to the candidate who sent it.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub pressed_at: i64,
    /// When the app stops waiting in this way.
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
        application_id: &str,
        wanted: CodeWanted,
    ) -> (Asked, oneshot::Receiver<String>) {
        let (typed, answer) = oneshot::channel();
        self.open()
            .insert(application_id.to_owned(), Open { wanted, typed });
        let asked = Asked {
            codes: Arc::clone(self),
            application_id: application_id.to_owned(),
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
    /// When the app last sent the form, or last gave the page to the candidate who sent it.
    pub pressed_at: i64,
}

/// The code that the site mailed, from the connected mailbox or from the candidate. Once the page
/// refuses a code the candidate types the next one, because the mailbox holds no newer code. `told`
/// hears each question that the app opens.
pub async fn wait_for_code(
    ctx: &Ctx,
    step: CodeStep,
    told: impl Fn(),
) -> Result<String, CoreError> {
    let Some(mailbox) = readable(ctx).await? else {
        return typed(ctx, &step, CodeMailbox::Off, None, told).await;
    };
    let is_locked = mailbox.error_code == Some(ErrorCode::MailRefused);
    let mail_error = if step.refused.is_some() || is_locked {
        mailbox.error_code
    } else {
        match mailed(ctx, &step, &told).await {
            Ok(code) => return Ok(code),
            Err(error) => {
                let broken = readable(ctx).await?.and_then(|mailbox| mailbox.error_code);
                Some(broken.unwrap_or(error.code()))
            }
        }
    };
    typed(ctx, &step, CodeMailbox::Passed, mail_error, told).await
}

/// The mailbox that the candidate lets the app read.
async fn readable(ctx: &Ctx) -> Result<Option<MailboxStatus>, CoreError> {
    let mail = mail::status(ctx.clone(), NoInput {}).await?;
    let is_open = |mailbox: &MailboxStatus| mail.is_on && mailbox.reads.is_some();
    Ok(mail.mailbox.filter(is_open))
}

/// Waits for the mail with the code. The candidate may type it first.
async fn mailed(ctx: &Ctx, step: &CodeStep, told: impl Fn()) -> Result<String, CoreError> {
    let limit = Deadline::MAIL_CODE;
    let wanted = step.wanted(ctx, CodeMailbox::Reading, None, limit);
    let (_asked, typed) = ctx.codes.ask(&step.application_id, wanted);
    told();
    let mail = mail::wait_for_verification(ctx, &step.application_id, step.pressed_at, limit);
    tokio::select! {
        code = typed => code.map_err(lost),
        found = mail => {
            let code = found?.code.filter(|code| code.chars().count() == step.length);
            let detail = "the mail holds no code of the length that the page wants";
            code.ok_or_else(|| CoreError::new(ErrorCode::MailUnreadable, detail))
        }
    }
}

async fn typed(
    ctx: &Ctx,
    step: &CodeStep,
    mailbox: CodeMailbox,
    mail_error: Option<ErrorCode>,
    told: impl Fn(),
) -> Result<String, CoreError> {
    let limit = Deadline::CODE_TYPED;
    let wanted = step.wanted(ctx, mailbox, mail_error, limit);
    let (_asked, typed) = ctx.codes.ask(&step.application_id, wanted);
    let _waits = Waiting::begin(ctx, &step.application_id, RunWants::EmailCode);
    told();
    let late = |_| CoreError::new(ErrorCode::EmailCodeNeeded, "nobody typed the code in time");
    let typed = ctx.clock.within(limit, typed).await;
    typed.map_err(late)?.map_err(lost)
}

fn lost(_: RecvError) -> CoreError {
    CoreError::new(ErrorCode::RunPanicked, "the wait for the code broke off")
}

impl CodeStep {
    fn wanted(
        &self,
        ctx: &Ctx,
        mailbox: CodeMailbox,
        mail_error: Option<ErrorCode>,
        limit: Deadline,
    ) -> CodeWanted {
        CodeWanted {
            sent_to: self.sent_to.clone(),
            length: u32::try_from(self.length).unwrap_or(u32::MAX),
            refused: self.refused.clone(),
            mailbox,
            mail_error,
            pressed_at: self.pressed_at,
            gives_up_at: limit.after(ctx.clock.now()),
        }
    }
}

/// Gets the code that the page wants. No model sees it.
pub(super) async fn got(
    filler: &Filler,
    refused: Option<String>,
    pressed_at: i64,
) -> Result<String, Stop> {
    let length = filler.sheet.code_boxes().await?.len();
    let step = CodeStep {
        application_id: filler.application_id.clone(),
        sent_to: filler.me.facts.email.clone(),
        length,
        refused,
        pressed_at,
    };
    let told = || {
        filler.run.progress(0.9, "code");
        if filler
            .run
            .core
            .waits
            .of(&filler.application_id)
            .wants
            .is_some()
        {
            filler.run.steps_aside();
        }
    };
    let code = wait_for_code(&filler.run.core, step, told).await;
    let code = code.map_err(|error| Stop::new(Status::Blocked, error.code(), error.detail()))?;
    if filler.sheet.code_boxes().await?.len() != length {
        let detail = "the page took its boxes for the code away";
        return Err(Stop::new(Status::Failed, ErrorCode::FormStuck, detail));
    }
    Ok(code)
}

/// Types the code where the page wants it. Some pages send the form at its last character.
pub(super) async fn type_in(sheet: &Sheet, code: &str) -> Result<(), BrowserError> {
    for (spot, character) in sheet.code_boxes().await?.iter().zip(code.chars()) {
        sheet.type_code(spot, character).await?;
    }
    Ok(())
}

/// Gives a form that waits the code its site mailed. The run types it and sends the form.
pub async fn answer(ctx: Ctx, input: TypedCode) -> Result<ApplicationForm, CoreError> {
    ctx.codes.answer(&input.id, &input.code)?;
    get(ctx, ApplicationInput { id: input.id }).await
}
