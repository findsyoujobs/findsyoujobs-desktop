use findsyoujobs_people::{Fault, Found, Who};
use serde::Deserialize;
use serde_json::Value;

use crate::link::Link;

#[derive(Deserialize)]
struct Me {
    name: String,
}

/// Whether the candidate is signed in. The site sends everyone else to its sign-in page.
pub(crate) async fn check(link: &mut Link, feed: &str) -> Result<Found, Fault> {
    link.open(feed).await?;
    name(link).await
}

/// Opens the sign-in page for the candidate, who types there, and waits until the site lets them in.
pub(crate) async fn sign_in(link: &mut Link, page: &str) -> Result<Found, Fault> {
    match link.open(page).await {
        Ok(()) | Err(Fault::SignedOut) => {}
        Err(fault) => return Err(fault),
    }
    let through: Result<Value, _> = link.see_from(Who::Candidate, "through", &[]).await;
    match through {
        Ok(_) => name(link).await,
        Err(Fault::TimedOut { .. }) => Err(Fault::SignedOut),
        Err(fault) => Err(fault),
    }
}

async fn name(link: &mut Link) -> Result<Found, Fault> {
    let Me { name } = link.see("me", &[]).await?;
    Ok(Found::Session { name })
}
