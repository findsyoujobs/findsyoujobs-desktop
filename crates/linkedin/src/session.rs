use findsyoujobs_people::{Fault, Found};
use serde::Deserialize;
use serde_json::Value;

use crate::link::{Link, changed};

const SIGN_IN_MS: u64 = 15 * 60 * 1_000;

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
    let is_through: Option<Value> = link.see_within("through", &[], SIGN_IN_MS).await?;
    if is_through.is_none() {
        return Err(Fault::SignedOut);
    }
    name(link).await
}

async fn name(link: &mut Link) -> Result<Found, Fault> {
    let me: Option<Me> = link.see("me", &[]).await?;
    let Me { name } = me.ok_or_else(|| changed("the candidate's own picture"))?;
    Ok(Found::Session { name })
}
