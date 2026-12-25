mod common;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use common::start;
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_store::Store;
use serde_json::{Value, json};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const RESUME: &str = "# Asha Raman

asha@example.com · +91 98450 31207

## Experience

### Senior Backend Engineer, Corvid Labs
Mar 2022 to now

- Cut the API's p99 from 900 ms to 120 ms for 4 million users.
- Led 5 engineers through a move from 1 database to 3.

### Backend Engineer, Halcyon Labs
Jul 2019 to Feb 2022

- Built the billing service that takes 40,000 payments a day.

## Education

B.E. Computer Science, PES University, 2015 to 2019
";

fn save(markdown: &str) -> Value {
    json!({ "markdown": markdown, "source_format": "md", "source_filename": "asha.md" })
}

fn open(folder: &TempDir) -> Result<Dispatcher, Box<dyn Error>> {
    let store = Arc::new(Store::open(folder.path())?);
    let ctx = Ctx::new(PathBuf::new(), store, Arc::new(Clock::start(0)))?;
    Ok(Dispatcher::start(ACTIONS, || ctx)?)
}

#[tokio::test]
async fn r4_8_each_save_bumps_the_version_and_the_newest_one_survives_a_restart() -> Outcome {
    let folder = TempDir::new()?;
    let dispatcher = open(&folder)?;
    assert_eq!(
        dispatcher.dispatch("resume.get", json!({})).await?,
        Value::Null
    );

    let before = Clock::start(0).now();
    let first = dispatcher.dispatch("resume.save", save(RESUME)).await?;
    let after = Clock::start(0).now();
    let at = first["updated_at"].as_i64().ok_or("no time")?;
    assert!((before..=after).contains(&at), "{before} {at} {after}");
    assert_eq!(
        first,
        json!({
            "markdown": RESUME,
            "version": 1,
            "source_format": "md",
            "source_filename": "asha.md",
            "updated_at": at,
            "warnings": [],
        })
    );
    assert_eq!(dispatcher.dispatch("resume.get", json!({})).await?, first);

    let typed = json!({ "markdown": "# Asha", "source_format": "typed", "source_filename": null });
    let second = dispatcher.dispatch("resume.save", typed).await?;
    assert_eq!(second["version"], 2);
    assert_eq!(second["source_filename"], Value::Null);
    drop(dispatcher);
    assert_eq!(
        open(&folder)?.dispatch("resume.get", json!({})).await?,
        second
    );
    Ok(())
}

#[tokio::test]
async fn r4_5_the_check_runs_on_every_save_and_every_read_and_blocks_none() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    let no_phone = RESUME.replace(" · +91 98450 31207", "");
    let no_dates = RESUME.replace("Mar 2022 to now", "");
    for (markdown, warnings) in [
        (
            no_phone.as_str(),
            json!([{ "code": "no_phone", "line": null }]),
        ),
        (
            no_dates.as_str(),
            json!([{ "code": "job_no_dates", "line": 7 }]),
        ),
        (
            "This lease begins on 1 May.",
            json!([{ "code": "not_a_resume", "line": null }]),
        ),
    ] {
        let saved = dispatcher.dispatch("resume.save", save(markdown)).await?;
        assert_eq!(saved["warnings"], warnings, "{markdown}");
        assert_eq!(dispatcher.dispatch("resume.get", json!({})).await?, saved);
    }
    Ok(())
}

#[tokio::test]
async fn a_resume_with_no_text_or_too_much_is_refused_and_the_kept_one_stays() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    let kept = dispatcher.dispatch("resume.save", save(RESUME)).await?;
    let too_long = "x".repeat(1_000_001);
    let unknown_format =
        json!({ "markdown": RESUME, "source_format": "doc", "source_filename": "a.doc" });
    for (refused, code) in [
        (save(""), ErrorCode::InvalidInput),
        (save(" \n\t\n"), ErrorCode::InvalidInput),
        (save(&too_long), ErrorCode::DocTooLarge),
        (unknown_format, ErrorCode::InvalidInput),
        (json!({ "markdown": RESUME }), ErrorCode::InvalidInput),
    ] {
        assert_eq!(
            dispatcher
                .dispatch("resume.save", refused)
                .await
                .map_err(|error| error.code()),
            Err(code)
        );
    }
    assert_eq!(dispatcher.dispatch("resume.get", json!({})).await?, kept);
    Ok(())
}
