use findsyoujobs_people::{Fault, Found, Line, Meter, Outcome, Person, Why};
use serde::Deserialize;

use crate::SENT;
use crate::human::one_line;
use crate::inbox;
use crate::link::{Link, changed};
use crate::name::is_same_person;
use crate::router;

const MOST_CHATS: u32 = 10;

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

fn settled(link: &Link, outcome: Outcome) -> Found {
    let rest_ms = link.rest_ms;
    Found::Settled { outcome, rest_ms }
}

fn not_sent(link: &Link, why: Why) -> Found {
    settled(link, Outcome::NotSent { why })
}

async fn profile(link: &mut Link, origin: &str, person: &Person) -> Result<Profile, Fault> {
    link.spend(Meter::Profiles).await?;
    link.open(&format!("{origin}/in/{}/", person.handle))
        .await?;
    let shown: Profile = link.see("profile", &[]).await?;
    if shown.degree.is_none() {
        return Err(changed("the person's degree"));
    }
    Ok(shown)
}

pub(crate) async fn invite(
    link: &mut Link,
    origin: &str,
    person: &Person,
    note: Option<&str>,
) -> Result<Found, Fault> {
    let shown = profile(link, origin, person).await?;
    if !is_same_person(&person.name, &shown.name) {
        return Ok(not_sent(link, Why::AnotherName));
    }
    if shown.is_invited {
        return Ok(not_sent(link, Why::AlreadyInvited));
    }
    if shown.degree == Some(1) {
        return Ok(not_sent(link, Why::AlreadyConnected));
    }
    link.look().await?;
    let name = shown.name.as_str();
    if !link.finds("invite", &[]).await? {
        link.click("more", &[]).await?;
        link.look().await?;
        if !link.finds("invite", &[]).await? {
            return if link.finds("unknownInvite", &[name]).await? {
                Err(changed("the person's own Connect"))
            } else {
                Ok(not_sent(link, Why::NoInvite))
            };
        }
    }
    let why = match through_form(link, name, note).await {
        Err(Fault::Transient { .. } | Fault::TimedOut { .. }) => None,
        Err(Fault::WrongChat { wanted }) => return Err(Fault::PageChanged { wanted }),
        ended => ended?,
    };
    if let Some(why) = why {
        return Ok(not_sent(link, why));
    }
    is_invited(link, origin, person).await
}

async fn through_form(
    link: &mut Link,
    name: &str,
    note: Option<&str>,
) -> Result<Option<Why>, Fault> {
    link.send(vec![Meter::Invites], "invite", &[]).await?;
    let form: Form = link.see("form", &[]).await?;
    if let Some(fault) = router::of_warning(&form.text) {
        return Err(fault);
    }
    if form.asks_for_email {
        return Ok(Some(Why::AsksForEmail));
    }
    if !form.text.contains(name) {
        return Err(changed("the person's name in the invite form"));
    }
    link.look().await?;
    match note {
        Some(note) if form.can_note => {
            link.unsent().await?;
            link.click("button", &["Add a note"]).await?;
            link.look().await?;
            link.type_in("note", &[], note).await?;
            link.look().await?;
            link.send(vec![Meter::Invites, Meter::Notes], "button", &["Send"])
                .await?;
        }
        Some(_) => return Err(changed("Add a note")),
        None if form.can_send => {
            link.unsent().await?;
            link.send(vec![Meter::Invites], "button", &["Send without a note"])
                .await?;
        }
        None => return Err(changed("Send without a note")),
    }
    link.wait_for("noForm").await?;
    Ok(None)
}

pub(crate) async fn is_invited(
    link: &mut Link,
    origin: &str,
    person: &Person,
) -> Result<Found, Fault> {
    link.open(&format!("{origin}{SENT}")).await?;
    link.wait_for("listed").await?;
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

pub(crate) async fn message(
    link: &mut Link,
    origin: &str,
    person: &Person,
    text: &str,
) -> Result<Found, Fault> {
    let shown = profile(link, origin, person).await?;
    if !is_same_person(&person.name, &shown.name) {
        return Ok(not_sent(link, Why::AnotherName));
    }
    if shown.degree != Some(1) {
        return Ok(not_sent(link, Why::NotConnected));
    }
    let name = shown.name.as_str();
    let mut closed = 0;
    while link.finds("chats", &[]).await? {
        if closed == MOST_CHATS {
            return Err(changed("a chat that closes"));
        }
        link.click("chats", &[]).await?;
        link.look().await?;
        closed += 1;
    }
    link.look().await?;
    if !link.finds("message", &[]).await? {
        return Err(changed("the person's own Message"));
    }
    link.click("message", &[]).await?;
    let draft: String = match link.see("ownChat", &[name]).await {
        Err(Fault::TimedOut { wanted }) if link.finds("box", &[]).await? => {
            return Err(Fault::WrongChat { wanted });
        }
        seen => seen?,
    };
    if !one_line(text).starts_with(&one_line(&draft)) {
        return Ok(not_sent(link, Why::DraftInTheWay));
    }
    link.type_in("writeIn", &[name], text).await?;
    link.look().await?;
    link.send(vec![Meter::Messages], "send", &[name]).await?;
    link.look().await?;
    let lines = link.read("lines", &[name]).await?;
    let outcome = if ends_with(&lines, name, text) {
        Outcome::Sent
    } else {
        Outcome::Unconfirmed
    };
    Ok(settled(link, outcome))
}

pub(crate) async fn is_messaged(
    link: &mut Link,
    origin: &str,
    person: &Person,
    text: &str,
) -> Result<Found, Fault> {
    let lines = inbox::thread(link, origin, &person.name).await?;
    let outcome = if ends_with(&lines, &person.name, text) {
        Outcome::Sent
    } else {
        Outcome::NotSent { why: Why::NotThere }
    };
    Ok(settled(link, outcome))
}

fn ends_with(lines: &[Line], person: &str, text: &str) -> bool {
    lines.last().is_some_and(|line| {
        let is_ours = !line.from.is_empty() && line.from != person;
        is_ours && one_line(&line.text) == one_line(text)
    })
}
