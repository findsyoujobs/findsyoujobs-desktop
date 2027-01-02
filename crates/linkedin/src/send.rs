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
    is_theirs: bool,
    degree: Option<u8>,
    is_invited: bool,
}

#[derive(Deserialize)]
struct Written {
    is_whole: bool,
    is_start: bool,
}

#[derive(Deserialize)]
struct Form {
    text: String,
    is_theirs: bool,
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

async fn profile(
    link: &mut Link,
    origin: &str,
    person: &Person,
) -> Result<Result<Profile, Why>, Fault> {
    link.spend(Meter::Profiles).await?;
    link.open(&format!("{origin}/in/{}/", person.handle))
        .await?;
    let shown: Profile = link.see("profile", &[&person.handle]).await?;
    if !shown.is_theirs {
        return Ok(Err(Why::ProfileMoved));
    }
    if shown.degree.is_none() {
        return Err(changed("the person's degree"));
    }
    if !is_same_person(&person.name, &shown.name) {
        return Ok(Err(Why::AnotherName));
    }
    Ok(Ok(shown))
}

pub(crate) async fn invite(
    link: &mut Link,
    origin: &str,
    person: &Person,
    note: Option<&str>,
) -> Result<Found, Fault> {
    let shown = match profile(link, origin, person).await? {
        Ok(shown) => shown,
        Err(why) => return Ok(not_sent(link, why)),
    };
    if shown.is_invited {
        return Ok(not_sent(link, Why::AlreadyInvited));
    }
    if shown.degree == Some(1) {
        return Ok(not_sent(link, Why::AlreadyConnected));
    }
    link.look().await?;
    let (name, handle) = (shown.name.as_str(), person.handle.as_str());
    if !link.finds("invite", &[handle]).await? {
        link.click("more", &[]).await?;
        link.look().await?;
        if !link.finds("invite", &[handle]).await? {
            return if link.finds("unknownInvite", &[name, handle]).await? {
                Err(changed("the person's own Connect"))
            } else {
                Ok(not_sent(link, Why::NoInvite))
            };
        }
    }
    let why = match through_form(link, name, handle, note).await {
        Err(Fault::Transient { .. } | Fault::TimedOut { .. }) => None,
        Err(Fault::WrongChat { wanted } | Fault::PageChanged { wanted }) => {
            let unknown = unknown_text(link).await?;
            return Err(unknown.unwrap_or(Fault::PageChanged { wanted }));
        }
        ended => ended?,
    };
    if let Some(why) = why {
        return Ok(not_sent(link, why));
    }
    is_invited(link, origin, person).await
}

async fn unknown_text(link: &mut Link) -> Result<Option<Fault>, Fault> {
    let strange: Vec<String> = link.read("strange", &[]).await?;
    let text = strange.join("\n");
    Ok((!text.is_empty()).then_some(Fault::UnknownText { text }))
}

async fn through_form(
    link: &mut Link,
    name: &str,
    handle: &str,
    note: Option<&str>,
) -> Result<Option<Why>, Fault> {
    link.send(vec![Meter::Invites], "invite", &[handle]).await?;
    let form: Form = link.see("form", &[name, handle]).await?;
    if let Some(fault) = router::of_warning(&form.text) {
        return Err(fault);
    }
    if form.asks_for_email {
        return Ok(Some(Why::AsksForEmail));
    }
    if let Some(unknown) = unknown_text(link).await? {
        link.unsent().await?;
        return Err(unknown);
    }
    if !form.is_theirs {
        return Err(changed("the person's name in the invite form"));
    }
    link.look().await?;
    match note {
        Some(note) if form.can_note => {
            link.unsent().await?;
            link.click("button", &["Add a note", name, handle]).await?;
            link.look().await?;
            let fields: Vec<u32> = link.read("fields", &[name, handle]).await?;
            for count in fields {
                eprintln!(
                    "the invite form showed {count} field(s) for the note before the first key"
                );
            }
            let typed = link.type_in("note", &[name, handle, note], note).await?;
            if one_line(&typed) != one_line(note) {
                return Err(changed("the whole note"));
            }
            link.look().await?;
            let meters = vec![Meter::Invites, Meter::Notes];
            link.send(meters, "sendNote", &[name, handle, note]).await?;
        }
        Some(_) => return Err(changed("Add a note")),
        None if form.can_send => {
            link.unsent().await?;
            let bare = ["Send without a note", name, handle];
            link.send(vec![Meter::Invites], "button", &bare).await?;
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

async fn held(link: &mut Link, them: &[&str; 4]) -> Result<Written, Fault> {
    let seen: Vec<Written> = link.read("held", them).await?;
    seen.into_iter().next().ok_or_else(|| Fault::WrongChat {
        wanted: "the person's own chat".to_owned(),
    })
}

async fn is_whole(link: &mut Link, them: &[&str; 4]) -> Result<bool, Fault> {
    let written = held(link, them).await?;
    if !written.is_whole && written.is_start {
        link.type_in("writeIn", them, "").await?;
    }
    Ok(written.is_whole)
}

pub(crate) async fn message(
    link: &mut Link,
    origin: &str,
    person: &Person,
    text: &str,
) -> Result<Found, Fault> {
    let shown = match profile(link, origin, person).await? {
        Ok(shown) => shown,
        Err(why) => return Ok(not_sent(link, why)),
    };
    if shown.degree != Some(1) {
        return Ok(not_sent(link, Why::NotConnected));
    }
    let (name, handle) = (shown.name.as_str(), person.handle.as_str());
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
    let ids: Vec<String> = link.read("message", &[handle]).await?;
    let [id] = ids.as_slice() else {
        return Err(changed("the person's own Message"));
    };
    let them = [name, handle, id, text];
    link.click("message", &[handle]).await?;
    let draft: Written = match link.see("ownChat", &them).await {
        Err(Fault::TimedOut { wanted }) if link.finds("box", &[]).await? => {
            return Err(Fault::WrongChat { wanted });
        }
        seen => seen?,
    };
    if !draft.is_start {
        return Ok(not_sent(link, Why::DraftInTheWay));
    }
    if let Err(fault) = link.type_in("writeIn", &them, text).await {
        return match held(link, &them).await {
            Ok(written) if !written.is_start => Ok(not_sent(link, Why::DraftInTheWay)),
            _ => Err(fault),
        };
    }
    link.look().await?;
    if !is_whole(link, &them).await? {
        return Ok(not_sent(link, Why::TextChanged));
    }
    match link.send(vec![Meter::Messages], "send", &them).await {
        Err(Fault::WrongChat { .. }) if !is_whole(link, &them).await? => {
            return Ok(not_sent(link, Why::TextChanged));
        }
        sent => sent?,
    }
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
