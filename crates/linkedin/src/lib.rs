//! Everything the app knows about LinkedIn. It asks the app for each act in the browser over a pair
//! of channels, and touches no database, no network and no clock itself.

mod human;
mod inbox;
mod link;
mod pacing;
mod people;
mod router;
mod send;
mod session;

use findsyoujobs_people::{Ask, Fault, Found, FromModule, ModuleEnd, Request};

use link::Link;

/// The site's name on a screen.
pub const NAME: &str = "LinkedIn";
pub const ORIGIN: &str = "https://www.linkedin.com";
/// The path of the list of the invites that wait for an answer.
pub const SENT: &str = "/mynetwork/invitation-manager/sent/";

/// The row of the site's job search for a visitor who is not signed in, in the form of `crates/sources/data/boards.toml`.
pub const JOB_SEARCH: &str = include_str!("../data/job_search.toml");

/// Serves 1 request over its end of the channel. Its last message is a result or an error.
pub async fn serve(request: Request, end: ModuleEnd) {
    let mut link = Link::new(end);
    let ended = match answer(&request, &mut link).await {
        Ok(found) => FromModule::Result(found),
        Err(fault) => FromModule::Error(fault),
    };
    if link.say(ended).await.is_err() {
        eprintln!("the app left before the {NAME} request ended");
    }
}

async fn answer(request: &Request, link: &mut Link) -> Result<Found, Fault> {
    let at = |path: &str| format!("{}{path}", request.origin);
    match &request.ask {
        Ask::Budgets { choices } => Ok(Found::Budgets {
            budgets: pacing::budgets(choices),
        }),
        Ask::Session => session::check(link, &at("/feed/")).await,
        Ask::SignIn => session::sign_in(link, &at("/login")).await,
        Ask::Companies { name } => {
            people::companies(link, &at("/search/results/companies/"), name).await
        }
        Ask::People {
            company,
            roles,
            page,
        } => people::at_company(link, &request.origin, company, roles, *page).await,
        Ask::Invite { person, note } => {
            send::invite(link, &request.origin, person, note.as_deref()).await
        }
        Ask::IsInvited { person } => send::is_invited(link, &request.origin, person).await,
        Ask::Message { person, text } => send::message(link, &request.origin, person, text).await,
        Ask::IsMessaged { person, text } => {
            send::is_messaged(link, &request.origin, person, text).await
        }
        Ask::Inbox => inbox::read(link, &request.origin).await,
        Ask::Thread { name } => Ok(Found::Thread {
            lines: inbox::thread(link, &request.origin, name).await?,
        }),
    }
}
