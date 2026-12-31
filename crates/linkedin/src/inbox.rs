use findsyoujobs_people::{Fault, Found, Line, Talk};
use serde::Deserialize;

use crate::link::{Link, changed};

#[derive(Deserialize)]
struct Chat {
    head: String,
}

async fn talks(link: &mut Link, origin: &str) -> Result<Vec<Talk>, Fault> {
    link.open(&format!("{origin}/messaging/")).await?;
    link.wait_for("inbox").await?;
    link.look().await?;
    link.read("talks", &[]).await
}

/// Who wrote last in each of the newest conversations, and who accepted an invite last.
pub(crate) async fn read(link: &mut Link, origin: &str) -> Result<Found, Fault> {
    let talks = talks(link, origin).await?;
    let connections = format!("{origin}/mynetwork/invite-connect/connections/");
    link.open(&connections).await?;
    link.wait_for("results").await?;
    link.look().await?;
    let accepted = link.read("connected", &[]).await?;
    Ok(Found::Inbox { talks, accepted })
}

/// What was said in the 1 conversation under this name, and nothing when the inbox lists none.
pub(crate) async fn thread(link: &mut Link, origin: &str, name: &str) -> Result<Vec<Line>, Fault> {
    let named = talks(link, origin).await?;
    match named.iter().filter(|talk| talk.name == name).count() {
        0 => return Ok(Vec::new()),
        1 => {}
        _ => return Err(changed("1 conversation with this name")),
    }
    link.click("talk", &[name]).await?;
    link.wait_for("said").await?;
    link.look().await?;
    let chat: Option<Chat> = link.see("box", &[]).await?;
    if !chat.is_some_and(|chat| chat.head.contains(name)) {
        return Err(changed("the person's name over the conversation"));
    }
    link.read("lines", &[]).await
}
