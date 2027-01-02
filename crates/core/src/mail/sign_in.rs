use findsyoujobs_mail::mailbox::Failure;
use findsyoujobs_mail::oauth::{App, Browser, SignIn};
use findsyoujobs_mail::{gmail, graph};
use findsyoujobs_store::mail::{self as rows, Provider};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Deserialize;
use url::Url;

use super::{MailStatus, PickedScope, answered, keep, off, status, trust};
use crate::app::NoInput;
use crate::clock::{Deadline, TimedOut};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::link::{OpenExternal, open_external};
use crate::secrets::Secret;

/// The app's own registration at Google and at Microsoft. The build reads each from its environment.
const GOOGLE_ID: Option<&str> = option_env!("FINDSYOUJOBS_GOOGLE_CLIENT_ID");
const GOOGLE_SECRET: Option<&str> = option_env!("FINDSYOUJOBS_GOOGLE_CLIENT_SECRET");
const MICROSOFT_ID: Option<&str> = option_env!("FINDSYOUJOBS_MICROSOFT_CLIENT_ID");

/// A provider with a sign-in of its own.
#[derive(Clone, Copy, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SignInAt {
    Google,
    Microsoft,
}

impl From<SignInAt> for Provider {
    fn from(at: SignInAt) -> Self {
        match at {
            SignInAt::Google => Self::Google,
            SignInAt::Microsoft => Self::Microsoft,
        }
    }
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
    pub goodbye: Goodbye,
}

/// What the user's browser shows once the sign-in ended, in their language.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Goodbye {
    /// The title once the mailbox is connected.
    pub connected: String,
    /// The title when it is not.
    pub failed: String,
    /// What each error code means.
    pub reasons: Vec<ErrorWords>,
    /// What the user can do now.
    pub back: String,
}

/// What an error code means, in the user's language.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ErrorWords {
    pub code: ErrorCode,
    pub words: String,
}

impl Goodbye {
    /// Ends the wait of the user's browser with the page that says how the sign-in ended.
    async fn say(&self, browser: Browser, error: Option<&CoreError>) {
        let mut lines = Vec::new();
        if let Some(error) = error {
            let reasons = self.reasons.iter();
            let reasons = reasons.filter(|reason| reason.code == error.code());
            lines.extend(reasons.map(|reason| reason.words.as_str()));
            if error.code() == ErrorCode::MailAppRefused {
                lines.push(error.detail());
            }
        }
        lines.push(&self.back);
        let title = error.map_or(&self.connected, |_| &self.failed);
        if let Err(error) = browser.show(title, &lines).await {
            eprintln!("the browser left before the sign-in ended: {error}");
        }
    }
}

/// The app as the provider knows it.
pub(super) fn app(ctx: &Ctx, at: SignInAt) -> Result<App, CoreError> {
    let stand_in = match at {
        SignInAt::Google => &ctx.mail.google,
        SignInAt::Microsoft => &ctx.mail.microsoft,
    };
    if let Some(app) = stand_in {
        return Ok(app.clone());
    }
    Ok(match at {
        SignInAt::Google => App::google(
            built_with("FINDSYOUJOBS_GOOGLE_CLIENT_ID", GOOGLE_ID)?,
            built_with("FINDSYOUJOBS_GOOGLE_CLIENT_SECRET", GOOGLE_SECRET)?,
        )?,
        SignInAt::Microsoft => App::microsoft(built_with(
            "FINDSYOUJOBS_MICROSOFT_CLIENT_ID",
            MICROSOFT_ID,
        )?)?,
    })
}

/// The value of a build setting that a provider needs.
fn built_with(name: &str, value: Option<&'static str>) -> Result<&'static str, CoreError> {
    let value = value.filter(|value| !value.is_empty());
    value.ok_or_else(|| {
        let detail = format!("this build of the app has no {name}");
        CoreError::new(ErrorCode::MailUnregistered, detail)
    })
}

/// Opens the provider's page in the candidate's own browser, waits for their answer, and keeps the
/// mailbox once they said yes. A second sign-in ends the wait of the first.
pub async fn sign_in(ctx: Ctx, input: SignInMailbox) -> Result<MailStatus, CoreError> {
    if !ctx.store.read(rows::settings).await?.is_on {
        return Err(off());
    }
    let app = app(&ctx, input.provider)?;
    let ended = ctx.mail.wait();
    let waiting = SignIn::start(&app).await?;
    let url = waiting.page(input.address.as_deref()).into();
    let late = |TimedOut| CoreError::new(ErrorCode::Timeout, "nobody answered on the page");
    let cancelled = || CoreError::new(ErrorCode::Cancelled, "the sign-in was cancelled");
    let answer = async {
        open_external(ctx.clone(), OpenExternal { url }).await?;
        Ok::<_, CoreError>(waiting.answer().await?)
    };
    let (browser, code) = tokio::select! {
        () = ended.cancelled() => return Err(cancelled()),
        answer = ctx.clock.within(Deadline::MAIL_SIGN_IN, answer) => answer.map_err(late)??,
    };
    let signed_in = tokio::select! {
        () = ended.cancelled() => Err(cancelled()),
        signed_in = redeem(&ctx, &waiting, input.provider, app.api.clone(), code) => signed_in,
    };
    let kept = match signed_in {
        Ok((address, refresh)) => {
            keep(
                &ctx,
                input.provider.into(),
                address,
                None,
                refresh,
                input.reads,
            )
            .await
        }
        Err(error) => Err(error),
    };
    input.goodbye.say(browser, kept.as_ref().err()).await;
    kept
}

/// The address of the mailbox that the candidate said yes for, and the token that reads it.
async fn redeem(
    ctx: &Ctx,
    waiting: &SignIn<'_>,
    at: SignInAt,
    api: Url,
    code: Result<String, Failure>,
) -> Result<(String, String), CoreError> {
    let trust = trust(ctx)?;
    let tokens = answered(ctx, waiting.tokens(&trust, &code?)).await?;
    let refresh = tokens.refresh.ok_or_else(|| {
        Failure::Unreadable("it gave no token that outlives this hour".to_owned())
    })?;
    let address = match at {
        SignInAt::Google => {
            let mailbox = gmail::Mailbox::new(&trust, api, tokens.access)?;
            answered(ctx, mailbox.address()).await?
        }
        SignInAt::Microsoft => {
            let mailbox = graph::Mailbox::new(&trust, api, tokens.access)?;
            answered(ctx, mailbox.has_inbox()).await?;
            let unnamed = || Failure::Unreadable("it did not name the account".to_owned());
            tokens.address.ok_or_else(unnamed)?
        }
    };
    Ok((address, refresh))
}

/// Ends a sign-in that waits for the candidate's answer.
pub async fn cancel_sign_in(ctx: Ctx, input: NoInput) -> Result<MailStatus, CoreError> {
    ctx.mail.end_wait();
    status(ctx, input).await
}

/// Tells Google that the app no longer needs its access. Microsoft has no address for that. The candidate waits
/// for nothing here: the app forgot the token already.
pub(super) fn revoke(ctx: &Ctx, token: Secret) {
    let ctx = ctx.clone();
    tokio::spawn(async move {
        let end = async {
            let (app, trust) = (app(&ctx, SignInAt::Google)?, trust(&ctx)?);
            answered(&ctx, app.revoke(&trust, token.expose())).await
        };
        if let Err(error) = end.await {
            eprintln!("Google did not hear that the candidate signed out: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r10_4_a_build_without_a_setting_of_a_provider_names_it() {
        assert_eq!(built_with("AN_ID", Some("an-id")).ok(), Some("an-id"));
        for missing in [None, Some("")] {
            let refused = built_with("A_SECRET", missing).err();
            let expected = CoreError::new(
                ErrorCode::MailUnregistered,
                "this build of the app has no A_SECRET",
            );
            assert_eq!(refused, Some(expected));
        }
    }
}
