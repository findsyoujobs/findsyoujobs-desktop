//! Casey, the chat agent (`coding-agent/specs/13-chat-agent.md` section 6).

mod autonomy;
mod chats;
mod reply;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::Ctx;
use findsyoujobs_store::Store;
use findsyoujobs_store::jobs::{Pay, ScannedJob};
use tempfile::TempDir;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

fn on(folder: &TempDir) -> Outcome<Ctx> {
    let store = Arc::new(Store::open(folder.path())?);
    Ok(Ctx::new(PathBuf::new(), store, Arc::new(Clock::start(0)))?)
}

fn context() -> Outcome<(Ctx, TempDir)> {
    let folder = TempDir::new()?;
    Ok((on(&folder)?, folder))
}

fn job(title: &str) -> ScannedJob {
    ScannedJob {
        canonical_url: Some(format!("https://boards.greenhouse.io/kelpie/{title}")),
        fingerprint: None,
        title: title.to_owned(),
        company: "Kelpie Pay".to_owned(),
        location_text: "Pune".to_owned(),
        workplace: "onsite",
        description: "We run payments on Kafka and Postgres.".to_owned(),
        posted_at: Some(0),
        posted_text: String::new(),
        pay: Pay::default(),
        source: "greenhouse",
        board_url: Some("https://boards.greenhouse.io/kelpie".to_owned()),
        job_types: "[]".to_owned(),
        trust_flags: "[]".to_owned(),
        search_text: title.to_lowercase(),
        role_key: None,
    }
}
