//! Which of the candidate's plans the app can use, through the maker's own command-line tool
//! (`coding-agent/specs/04-onboarding.md`, R4.31).

#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;

use super::Provider;
use super::settings::ProviderInput;
use super::tools::{Installed, PROGRAM, SignIn};
use crate::clock::Clock;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// How a plan's tool stands on this computer.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Subscription {
    pub provider: Provider,
    pub state: SubscriptionState,
    /// The email of the account, or null when the tool names none.
    pub account: Option<String>,
    /// The maker's own word for the plan, such as `pro`, or null when the tool names none.
    pub plan: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionState {
    Missing,
    SignedOut,
    /// Signed in with an API key, so each call costs money and no plan covers it.
    PaysPerCall,
    SignedIn,
}

/// The input is a provider that has a tool. It makes no call to a model.
pub async fn check(ctx: Ctx, input: ProviderInput) -> Result<Subscription, CoreError> {
    let provider = input.provider;
    provider.supported()?;
    if provider != Provider::Claude {
        let detail = format!("{} is no plan of a tool", provider.name());
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    let (state, account, plan) = match ctx.tools.find(&ctx.clock).await? {
        None => (SubscriptionState::Missing, None, None),
        Some(installed) => match installed.sign_in(&ctx.clock).await? {
            SignIn::Nobody => (SubscriptionState::SignedOut, None, None),
            SignIn::PaysPerCall => (SubscriptionState::PaysPerCall, None, None),
            SignIn::Plan { account, plan } => (SubscriptionState::SignedIn, account, plan),
        },
    };
    Ok(Subscription {
        provider,
        state,
        account,
        plan,
    })
}

/// Fails unless the tool is signed in to a plan now. The candidate can sign out, or sign in with an API
/// key, at any time, so the app asks before every call.
pub(super) async fn on_a_plan(clock: &Clock, tool: &Installed) -> Result<(), CoreError> {
    let (code, why) = match tool.sign_in(clock).await? {
        SignIn::Plan { .. } => return Ok(()),
        SignIn::Nobody => (ErrorCode::CliSignedOut, "nobody is signed in to"),
        SignIn::PaysPerCall => (ErrorCode::CliPaysPerCall, "an API key pays for"),
    };
    Err(CoreError::new(code, format!("{why} {PROGRAM}")))
}

/// The tool as a call needs it.
pub(super) async fn installed(ctx: &Ctx) -> Result<Installed, CoreError> {
    let found = ctx.tools.find(&ctx.clock).await?;
    found.ok_or_else(|| {
        let detail = format!("{PROGRAM} is not on this computer");
        CoreError::new(ErrorCode::CliMissing, detail)
    })
}
