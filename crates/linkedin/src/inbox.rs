use findsyoujobs_people::{Fault, Found, Line, Talk};
use serde_json::Value;

use crate::link::{Link, changed};

async fn talks(link: &mut Link, origin: &str) -> Result<Vec<Talk>, Fault> {
    link.open(&format!("{origin}/messaging/")).await?;
    link.wait_for("inbox").await?;
    link.look().await?;
    link.read("talks", &[]).await
}

pub(crate) async fn read(link: &mut Link, origin: &str) -> Result<Found, Fault> {
    let talks = talks(link, origin).await?;
    let connections = format!("{origin}/mynetwork/invite-connect/connections/");
    link.open(&connections).await?;
    link.wait_for("results").await?;
    link.look().await?;
    let accepted = link.read("connected", &[]).await?;
    Ok(Found::Inbox { talks, accepted })
}

pub(crate) async fn thread(link: &mut Link, origin: &str, name: &str) -> Result<Vec<Line>, Fault> {
    let named = talks(link, origin).await?;
    match named.iter().filter(|talk| talk.name == name).count() {
        0 => return Ok(Vec::new()),
        1 => {}
        _ => return Err(changed("1 conversation with this name")),
    }
    link.click("talk", &[name]).await?;
    link.see::<Value>("chatWith", &[name]).await?;
    link.see::<Value>("said", &[name]).await?;
    link.look().await?;
    link.read("lines", &[name]).await
}
