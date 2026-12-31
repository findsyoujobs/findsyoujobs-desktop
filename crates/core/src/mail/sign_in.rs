use findsyoujobs_mail::gmail;
use findsyoujobs_mail::mailbox::Failure;
use findsyoujobs_mail::oauth::{App, SignIn};
use findsyoujobs_store::mail::{self as rows, Provider};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Deserialize;

use super::{MailStatus, PickedScope, answered, keep, off, status, trust};
use crate::app::NoInput;
use crate::clock::{Deadline, TimedOut};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::link::{OpenExternal, open_external};
use crate::secrets::Secret;

/// The app's own registration at Google. The build reads it from its environment.
const GOOGLE_ID: Option<&str> = option_env!("FINDSYOUJOBS_GOOGLE_CLIENT_ID");
const GOOGLE_SECRET: Option<&str> = option_env!("FINDSYOUJOBS_GOOGLE_CLIENT_SECRET");

/// A provider with a sign-in of its own.
#[derive(Clone, Copy, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SignInAt {
    Google,
    Microsoft,
}

/// The input of `mail.sign_in`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SignInMailbox {
    pub provider: SignInAt,
    /// The mailbox that the provider's page offers first.
    pub address: Option<String>,
    /// What the app may read. Without it, the app signs in and reads nothing until
    /// `mail.settings.set` names it.
    pub reads: Option<PickedScope>,
    /// What the user's browser shows once they answered, in their language.
    pub goodbye: String,
}

pub(super) fn google(ctx: &Ctx) -> Result<App, CoreError> {
    if let Some(app) = &ctx.mail.google {
        return Ok(app.clone());
    }
    let id = GOOGLE_ID.filter(|id| !id.is_empty());
    let id = id.ok_or_else(|| unregistered("this build has no client id of Google"))?;
    Ok(App::google(id, GOOGLE_SECRET)?)
}

fn unregistered(detail: &str) -> CoreError {
    CoreError::new(ErrorCode::MailUnregistered, detail)
}

/// Opens the provider's page in the candidate's own browser, waits for their answer, and keeps the
/// mailbox once they said yes. A second sign-in ends the wait of the first.
pub async fn sign_in(ctx: Ctx, input: SignInMailbox) -> Result<MailStatus, CoreError> {
    if !ctx.store.read(rows::settings).await?.is_on {
        return Err(off());
    }
    let app = match input.provider {
        SignInAt::Google => google(&ctx)?,
        SignInAt::Microsoft => return Err(unregistered("the app has no reader for Microsoft yet")),
    };
    let ended = ctx.mail.wait();
    let trust = trust(&ctx)?;
    let waiting = SignIn::start(&app).await?;
    let url = waiting.page(input.address.as_deref()).into();
    let answer = async {
        open_external(ctx.clone(), OpenExternal { url }).await?;
        Ok::<_, CoreError>(waiting.finish(&trust, &input.goodbye).await?)
    };
    let tokens = tokio::select! {
        () = ended.cancelled() => {
            return Err(CoreError::new(ErrorCode::Cancelled, "the sign-in was cancelled"));
        }
        tokens = ctx.clock.within(Deadline::MAIL_SIGN_IN, answer) => tokens,
    };
    let late = |TimedOut| CoreError::new(ErrorCode::Timeout, "nobody answered on the page");
    let tokens = tokens.map_err(late)??;
    let refresh = tokens.refresh.ok_or_else(|| {
        Failure::Unreadable("it gave no token that outlives this hour".to_owned())
    })?;
    let mailbox = gmail::Mailbox::new(&trust, app.api, tokens.access)?;
    let address = answered(&ctx, mailbox.address()).await?;
    keep(&ctx, Provider::Google, address, None, refresh, input.reads).await
}

/// Ends a sign-in that waits for the candidate's answer.
pub async fn cancel_sign_in(ctx: Ctx, input: NoInput) -> Result<MailStatus, CoreError> {
    ctx.mail.end_wait();
    status(ctx, input).await
}

/// Tells Google that the app no longer needs its access. The candidate waits for nothing here: the
/// app forgot the token already.
pub(super) fn revoke(ctx: &Ctx, token: Secret) {
    let ctx = ctx.clone();
    tokio::spawn(async move {
        let end = async {
            let (app, trust) = (google(&ctx)?, trust(&ctx)?);
            answered(&ctx, app.revoke(&trust, token.expose())).await
        };
        if let Err(error) = end.await {
            eprintln!("Google did not hear that the candidate signed out: {error}");
        }
    });
}
