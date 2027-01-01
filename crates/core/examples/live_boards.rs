//! Scans 1 job board that the app reads in Chrome, for 1 title in 1 place, and prints what the app keeps.
//!
//! It runs by hand, because no test may use the network:
//! `cargo run -p findsyoujobs-core --example live_boards -- xing DE "Software Engineer" Berlin`

use std::error::Error;
use std::sync::Arc;

use findsyoujobs_core::browser::Screen;
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_store::Store;
use serde_json::json;
use tempfile::TempDir;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut asked = std::env::args().skip(1);
    let mut next = || {
        asked
            .next()
            .ok_or("give a board, a country, a title and a place")
    };
    let (board, country, title, place) = (next()?, next()?, next()?, next()?);
    let folder = TempDir::with_prefix("findsyoujobs-live-boards-")?;
    let store = Arc::new(Store::open(folder.path())?);
    let mut ctx = Ctx::new(folder.path().to_owned(), store, Arc::new(Clock::start(0)))?;
    ctx.secrets = Secrets::in_memory()?;
    let boards = ctx.job_boards.iter().filter(|row| row.name == board);
    ctx.job_boards = boards.cloned().collect::<Vec<_>>().leak();
    ctx.browser.is_on(Screen {
        width: 3456,
        height: 2234,
        scale: 2.0,
    });
    let no_registry = |db: &_| {
        Ok(findsyoujobs_store::Connection::execute(
            db,
            "DELETE FROM sources",
            [],
        )?)
    };
    ctx.store.write(no_registry).await?;
    tokio::spawn(dispatch_loop(ctx.clone()));
    let app = Dispatcher::start(ACTIONS, || ctx.clone())?;
    app.dispatch("settings.update", json!({ "country": country }))
        .await?;
    let place = app
        .dispatch("places.suggest", json!({ "text": place }))
        .await?["places"][0]
        .take();
    println!("{board}: {title} in {}", place["label"]);
    let search = json!({ "titles": [title], "places": [place] });
    app.dispatch("prefs.save", search).await?;
    let mut events = ctx.events.subscribe();
    let scan = app.dispatch("scan.run", json!({})).await?;
    let ended = loop {
        events.recv().await?;
        let now = app
            .dispatch("operations.get", json!({ "id": scan["id"] }))
            .await?;
        if !["queued", "running"].contains(&now["state"].as_str().unwrap_or_default()) {
            break now;
        }
    };
    println!("the scan {}, {}", ended["state"], ended["error_code"]);
    let sources = app.dispatch("sources.list", json!({})).await?;
    println!("{:#}", sources["last_scan"]);
    let list = app.dispatch("jobs.list", json!({ "limit": 100 })).await?;
    let mut with_text = 0;
    for (at, job) in list["jobs"].as_array().into_iter().flatten().enumerate() {
        let whole = app.dispatch("jobs.get", json!({ "id": job["id"] })).await?;
        let text = whole["description"].as_str().map_or(0, str::len);
        with_text += usize::from(text > 0);
        if at < 3 {
            for fact in [
                "title",
                "company",
                "location",
                "workplace",
                "pay",
                "posted_at",
            ] {
                println!("{fact}: {}", job[fact]);
            }
            println!("link: {}\n{text} bytes of text\n", whole["url"]);
        }
    }
    println!(
        "{} jobs fit, {with_text} with their text",
        list["jobs"].as_array().map_or(0, Vec::len)
    );
    ctx.browser.close().await;
    Ok(())
}
