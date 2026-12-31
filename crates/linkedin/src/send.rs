use serde::Deserialize;
use serde_json::Value;

use crate::human;
use crate::inbox;
use crate::link::{Link, changed};
use crate::message::{Fault, Found, Line, Outcome, Person, Why};
use crate::pacing::Meter;
use crate::router;

#[derive(Deserialize)]
struct Profile {
    name: String,
    degree: Option<u8>,
    is_invited: bool,
}

#[derive(Deserialize)]
struct Form {
    text: String,
    asks_for_email: bool,
    can_send: bool,
    can_note: bool,
}

#[derive(Deserialize)]
struct Chat {
    head: String,
    text: String,
}

fn settled(link: &mut Link, outcome: Outcome) -> Found {
    let rest_ms = human::rest_between_sends(&mut link.rng);
    Found::Settled { outcome, rest_ms }
}

fn not_sent(link: &mut Link, why: Why) -> Found {
    settled(link, Outcome::NotSent { why })
}

async fn profile(link: &mut Link, origin: &str, person: &Person) -> Result<Profile, Fault> {
    link.spend(Meter::Profiles).await?;
    link.open(&format!("{origin}/in/{}/", person.handle))
        .await?;
    let shown: Option<Profile> = link.see("profile", &[]).await?;
    shown.ok_or_else(|| changed("the name on the profile"))
}

/// Sends 1 invite, and reads the site's own list of sent invites to say how it ended.
pub(crate) async fn invite(
    link: &mut Link,
    origin: &str,
    person: &Person,
    note: Option<&str>,
) -> Result<Found, Fault> {
    let shown = profile(link, origin, person).await?;
    if shown.is_invited {
        return Ok(not_sent(link, Why::AlreadyInvited));
    }
    if shown.degree == Some(1) {
        return Ok(not_sent(link, Why::AlreadyConnected));
    }
    link.look().await?;
    let name = shown.name.as_str();
    let is_on_page = !link.read::<Value>("invite", &[name]).await?.is_empty();
    if !is_on_page {
        link.click("more", &[]).await?;
        link.look().await?;
        if link
            .read::<Value>("inviteInMenu", &[name])
            .await?
            .is_empty()
        {
            return Ok(not_sent(link, Why::NoInvite));
        }
    }
    let mut meters = vec![Meter::Invites];
    meters.extend(note.map(|_| Meter::Notes));
    link.commit(meters).await?;
    let button = if is_on_page { "invite" } else { "inviteInMenu" };
    let why = match through_form(link, button, name, note).await {
        Ok(why) => why,
        Err(fault) if stops(&fault) => return Err(fault),
        Err(_) => None,
    };
    if let Some(why) = why {
        return Ok(not_sent(link, why));
    }
    is_invited(link, origin, person).await
}

/// The site said that nothing went out, or the app left. Any other fault leaves the send in doubt.
fn stops(fault: &Fault) -> bool {
    matches!(fault, Fault::LimitReached { .. } | Fault::Cancelled)
}

/// Goes through the form that the invite button opens. It gives the reason when the form refuses.
async fn through_form(
    link: &mut Link,
    button: &str,
    name: &str,
    note: Option<&str>,
) -> Result<Option<Why>, Fault> {
    link.click(button, &[name]).await?;
    let form: Option<Form> = link.see("form", &[]).await?;
    let Some(form) = form else {
        return Ok(None);
    };
    if let Some(fault @ Fault::LimitReached { .. }) = router::of_warning(&form.text) {
        return Err(fault);
    }
    if form.asks_for_email {
        return Ok(Some(Why::AsksForEmail));
    }
    link.look().await?;
    match note {
        Some(note) if form.can_note => {
            link.click("button", &["Add a note"]).await?;
            link.look().await?;
            link.type_in("note", note).await?;
            link.look().await?;
            link.click("button", &["Send"]).await?;
        }
        Some(_) => return Err(changed("Add a note")),
        None if form.can_send => link.click("button", &["Send without a note"]).await?,
        None => return Err(changed("Send without a note")),
    }
    let _: Option<Value> = link.see("noForm", &[]).await?;
    Ok(None)
}

/// Reads the site's list of sent invites.
pub(crate) async fn is_invited(
    link: &mut Link,
    origin: &str,
    person: &Person,
) -> Result<Found, Fault> {
    link.open(&format!("{origin}/mynetwork/invitation-manager/sent/"))
        .await?;
    if link.see::<Value>("listed", &[]).await?.is_none() {
        return Ok(settled(link, Outcome::Unconfirmed));
    }
    let invited: Vec<String> = link.read("invited", &[]).await?;
    let is_there = invited
        .iter()
        .any(|handle| handle.eq_ignore_ascii_case(&person.handle));
    Ok(if is_there {
        settled(link, Outcome::Sent)
    } else {
        not_sent(link, Why::NotThere)
    })
}

/// Sends 1 message to a connection, and reads the thread to say how it ended.
pub(crate) async fn message(
    link: &mut Link,
    origin: &str,
    person: &Person,
    text: &str,
) -> Result<Found, Fault> {
    let shown = profile(link, origin, person).await?;
    if shown.degree != Some(1) {
        return Ok(not_sent(link, Why::NotConnected));
    }
    let name = shown.name.as_str();
    while !link.read::<Value>("chats", &[]).await?.is_empty() {
        link.click("chats", &[]).await?;
        link.look().await?;
    }
    link.look().await?;
    link.commit(vec![Meter::Messages]).await?;
    link.click("message", &[name]).await?;
    let chat: Option<Chat> = link.see("box", &[]).await?;
    let chat = chat.ok_or_else(|| changed("the box of a new message"))?;
    if !chat.head.contains(name) {
        return Err(changed("the person's name over the message box"));
    }
    if !chat.text.is_empty() {
        return Ok(not_sent(link, Why::DraftInTheWay));
    }
    link.type_in("writeIn", text).await?;
    link.look().await?;
    link.click("send", &[]).await?;
    link.look().await?;
    let outcome = last_is(link, text).await?;
    Ok(settled(link, outcome))
}

/// Opens the thread with a connection again, and reads whether this text is its last.
pub(crate) async fn is_messaged(
    link: &mut Link,
    origin: &str,
    person: &Person,
    text: &str,
) -> Result<Found, Fault> {
    let lines = inbox::thread(link, origin, &person.name).await?;
    let outcome = if lines.iter().any(|line| line.text == flat(text)) {
        Outcome::Sent
    } else {
        Outcome::NotSent { why: Why::NotThere }
    };
    Ok(settled(link, outcome))
}

async fn last_is(link: &mut Link, text: &str) -> Result<Outcome, Fault> {
    let lines: Vec<Line> = link.read("lines", &[]).await?;
    let is_last = lines.last().is_some_and(|line| line.text == flat(text));
    Ok(if is_last {
        Outcome::Sent
    } else {
        Outcome::Unconfirmed
    })
}

fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
