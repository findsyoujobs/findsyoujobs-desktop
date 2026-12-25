mod common;
#[path = "common/model.rs"]
mod model;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use common::{context, start};
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::Store;
use model::{connect_to, streamed};
use serde_json::{Value, json};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const PUNE: u32 = 1_259_229;

async fn code(app: &Dispatcher, action: &str, input: Value) -> Result<ErrorCode, Value> {
    match app.dispatch(action, input).await {
        Ok(output) => Err(output),
        Err(error) => Ok(error.code()),
    }
}

async fn save_resume(app: &Dispatcher, markdown: &str) -> Outcome {
    let input = json!({ "markdown": markdown, "source_format": "typed" });
    app.dispatch("resume.save", input).await?;
    Ok(())
}

async fn complete(app: &Dispatcher, step: &str) -> Result<Value, Box<dyn Error>> {
    let input = json!({ "step": step });
    Ok(app.dispatch("onboarding.complete", input).await?["step"].take())
}

/// An app whose model is `fake`, with a kept resume.
async fn connected(fake: &FakeLlm) -> Result<(Dispatcher, TempDir), Box<dyn Error>> {
    let (ctx, folder) = context()?;
    connect_to(fake, &ctx).await?;
    let app = Dispatcher::start(ACTIONS, || ctx)?;
    save_resume(&app, "# Asha Raman\n\nBackend engineer").await?;
    Ok((app, folder))
}

#[tokio::test]
async fn r4_18_a_new_user_goes_through_every_step_and_never_comes_back() -> Outcome {
    let app = start(ACTIONS)?;
    let state = app.dispatch("onboarding.state", json!({})).await?;
    assert_eq!(state, json!({ "step": "language" }));
    assert_eq!(complete(&app, "language").await?, "model");
    assert_eq!(complete(&app, "model").await?, "resume");
    save_resume(&app, "# Asha Raman").await?;
    assert_eq!(complete(&app, "resume").await?, "wanted");
    app.dispatch("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    assert_eq!(complete(&app, "wanted").await?, "done");
    assert_eq!(complete(&app, "language").await?, "done");
    Ok(())
}

#[tokio::test]
async fn r4_18_a_step_out_of_order_is_refused_and_a_completed_one_changes_nothing() -> Outcome {
    let app = start(ACTIONS)?;
    for step in ["model", "resume", "wanted", "done", "payment"] {
        let refused = code(&app, "onboarding.complete", json!({ "step": step })).await;
        assert_eq!(refused, Ok(ErrorCode::InvalidInput), "{step}");
    }
    complete(&app, "language").await?;
    assert_eq!(complete(&app, "language").await?, "model");
    let state = app.dispatch("onboarding.state", json!({})).await?;
    assert_eq!(state, json!({ "step": "model" }));
    Ok(())
}

#[tokio::test]
async fn r4_18_the_resume_step_needs_a_resume_and_the_last_one_a_title() -> Outcome {
    let app = start(ACTIONS)?;
    complete(&app, "language").await?;
    complete(&app, "model").await?;
    let resume = json!({ "step": "resume" });
    let refused = code(&app, "onboarding.complete", resume).await;
    assert_eq!(refused, Ok(ErrorCode::NoResume));
    save_resume(&app, "# Asha Raman").await?;
    complete(&app, "resume").await?;
    let wanted = json!({ "step": "wanted" });
    let refused = code(&app, "onboarding.complete", wanted).await;
    assert_eq!(refused, Ok(ErrorCode::NoTitle));
    app.dispatch("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    app.dispatch("prefs.save", json!({ "titles": [] })).await?;
    app.dispatch("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    complete(&app, "wanted").await?;
    let emptied = code(&app, "prefs.save", json!({ "titles": [" "] })).await;
    assert_eq!(emptied, Ok(ErrorCode::NoTitle));
    let prefs = app.dispatch("prefs.get", json!({})).await?;
    assert_eq!(prefs["titles"], json!(["Pilot"]));
    Ok(())
}

#[tokio::test]
async fn r4_18_a_quit_between_2_steps_comes_back_to_the_step_with_what_was_picked() -> Outcome {
    let folder = TempDir::new()?;
    let open = || -> Result<(Arc<Store>, Dispatcher), Box<dyn Error>> {
        let store = Arc::new(Store::open(folder.path())?);
        let clock = Arc::new(Clock::start(0));
        let ctx = Ctx::new(PathBuf::new(), Arc::clone(&store), clock)?;
        Ok((store, Dispatcher::start(ACTIONS, || ctx)?))
    };
    let (store, app) = open()?;
    app.dispatch("settings.update", json!({ "country": "IN" }))
        .await?;
    complete(&app, "language").await?;
    app.dispatch("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    store.close()?;

    let (_store, app) = open()?;
    let state = app.dispatch("onboarding.state", json!({})).await?;
    assert_eq!(state, json!({ "step": "model" }));
    let prefs = app.dispatch("prefs.get", json!({})).await?;
    assert_eq!(prefs["titles"], json!(["Pilot"]));
    assert_eq!(prefs["default_currency"], "INR");
    Ok(())
}

#[tokio::test]
async fn r4_9_the_preferences_start_open_and_a_save_changes_only_what_it_names() -> Outcome {
    let app = start(ACTIONS)?;
    let mut expected = json!({
        "titles": [],
        "places": [],
        "workplaces": ["remote", "hybrid", "onsite"],
        "job_types": [
            "full_time", "part_time", "contract", "temporary",
            "internship", "volunteer", "per_diem", "other",
        ],
        "pay_floor": null,
        "freshness_days": null,
        "exclude_companies": [],
        "exclude_keywords": [],
        "default_currency": null,
        "suggested": null,
    });
    assert_eq!(app.dispatch("prefs.get", json!({})).await?, expected);
    for (patch, field, after) in [
        (
            json!({ "titles": ["  Backend   Engineer ", "backend engineer", "", "SRE"] }),
            "titles",
            json!(["Backend Engineer", "SRE"]),
        ),
        (
            json!({ "places": [
                { "geonames_id": PUNE, "label": "a stale label", "kind": "city" },
                { "geonames_id": PUNE, "label": "Pune", "kind": "city" },
                { "geonames_id": null, "label": "Bay Area", "kind": "area" },
                { "geonames_id": null, "label": " Koregaon  Park ", "kind": "typed" },
                { "geonames_id": null, "label": "Remote", "kind": "remote" },
            ] }),
            "places",
            json!([
                { "geonames_id": PUNE, "label": "Pune, Maharashtra, India", "kind": "city" },
                { "geonames_id": null, "label": "Bay Area", "kind": "area" },
                { "geonames_id": null, "label": "Koregaon Park", "kind": "typed" },
                { "geonames_id": null, "label": "Remote", "kind": "remote" },
            ]),
        ),
        (
            json!({ "workplaces": ["onsite", "remote"] }),
            "workplaces",
            json!(["remote", "onsite"]),
        ),
        (
            json!({ "job_types": ["contract"] }),
            "job_types",
            json!(["contract"]),
        ),
        (
            json!({ "pay_floor": { "amount": 2_500_000, "currency": "INR" } }),
            "pay_floor",
            json!({ "amount": 2_500_000, "currency": "INR" }),
        ),
        (json!({ "freshness_days": 7 }), "freshness_days", json!(7)),
        (
            json!({ "exclude_companies": ["Acme"] }),
            "exclude_companies",
            json!(["Acme"]),
        ),
        (
            json!({ "exclude_keywords": ["clearance"] }),
            "exclude_keywords",
            json!(["clearance"]),
        ),
        (json!({ "pay_floor": null }), "pay_floor", Value::Null),
        (
            json!({ "freshness_days": null }),
            "freshness_days",
            Value::Null,
        ),
    ] {
        expected[field] = after;
        assert_eq!(app.dispatch("prefs.save", patch).await?, expected);
        assert_eq!(app.dispatch("prefs.get", json!({})).await?, expected);
    }
    Ok(())
}

#[tokio::test]
async fn r4_16_a_broken_preference_is_refused_and_the_old_ones_stay() -> Outcome {
    let app = start(ACTIONS)?;
    let before = app.dispatch("prefs.get", json!({})).await?;
    let many: Vec<String> = (0..101).map(|number| format!("title {number}")).collect();
    for refused in [
        json!({ "titles": many }),
        json!({ "titles": ["a".repeat(101)] }),
        json!({ "titles": null }),
        json!({ "titles": "Pilot" }),
        json!({ "workplaces": [] }),
        json!({ "workplaces": ["moon"] }),
        json!({ "job_types": [] }),
        json!({ "freshness_days": 2 }),
        json!({ "pay_floor": { "amount": 0, "currency": "INR" } }),
        json!({ "pay_floor": { "amount": -5, "currency": "INR" } }),
        json!({ "pay_floor": { "amount": 5, "currency": "XYZ" } }),
        json!({ "pay_floor": { "amount": 5 } }),
        json!({ "places": [{ "geonames_id": 1, "label": "Pune", "kind": "city" }] }),
        json!({ "places": [{ "geonames_id": null, "label": "Pune", "kind": "city" }] }),
        json!({ "places": [{ "geonames_id": null, "label": "Narnia", "kind": "area" }] }),
        json!({ "places": [{ "geonames_id": null, "label": " - ", "kind": "typed" }] }),
        json!({ "suggested": { "titles": ["Pilot"], "is_old": false } }),
    ] {
        let answer = code(&app, "prefs.save", refused.clone()).await;
        assert_eq!(answer, Ok(ErrorCode::InvalidInput), "{refused}");
    }
    assert_eq!(app.dispatch("prefs.get", json!({})).await?, before);
    Ok(())
}

#[tokio::test]
async fn r4_30_a_new_country_changes_the_default_currency_and_no_pay_the_user_typed() -> Outcome {
    let app = start(ACTIONS)?;
    let set = |country: &str| app.dispatch("settings.update", json!({ "country": country }));
    set("IN").await?;
    let floor = json!({ "amount": 2_500_000, "currency": "INR" });
    app.dispatch("prefs.save", json!({ "pay_floor": floor }))
        .await?;
    set("DE").await?;
    let prefs = app.dispatch("prefs.get", json!({})).await?;
    assert_eq!(prefs["default_currency"], "EUR");
    assert_eq!(prefs["pay_floor"], floor);
    Ok(())
}

#[tokio::test]
async fn r4_21_the_titles_of_the_resume_become_the_users_titles_when_they_have_none() -> Outcome {
    let fake = FakeLlm::start().await?;
    fake.script(streamed(
        "```json\n{\"titles\": [\"Backend Engineer\", \"Site Reliability Engineer\"]}\n```",
    ));
    let (app, _folder) = connected(&fake).await?;
    let prefs = app.dispatch("titles.from_resume", json!({})).await?;
    let titles = json!(["Backend Engineer", "Site Reliability Engineer"]);
    assert_eq!(prefs["titles"], titles);
    assert_eq!(
        prefs["suggested"],
        json!({ "titles": titles, "is_old": false })
    );
    assert_eq!(app.dispatch("prefs.get", json!({})).await?, prefs);
    assert_eq!(fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn r4_21_a_second_suggestion_leaves_the_users_titles_alone() -> Outcome {
    let fake = FakeLlm::start().await?;
    fake.script(streamed("{\"titles\": [\"Backend Engineer\", \"SRE\"]}"));
    fake.script(streamed("{\"titles\": [\"Platform Engineer\"]}"));
    let (app, _folder) = connected(&fake).await?;
    app.dispatch("titles.from_resume", json!({})).await?;
    app.dispatch("prefs.save", json!({ "titles": ["SRE"] }))
        .await?;

    save_resume(&app, "# Asha Raman\n\nPlatform engineer").await?;
    let prefs = app.dispatch("prefs.get", json!({})).await?;
    assert_eq!(prefs["titles"], json!(["SRE"]));
    assert_eq!(
        prefs["suggested"],
        json!({ "titles": ["Backend Engineer", "SRE"], "is_old": true })
    );

    let prefs = app.dispatch("titles.from_resume", json!({})).await?;
    assert_eq!(prefs["titles"], json!(["SRE"]));
    assert_eq!(
        prefs["suggested"],
        json!({ "titles": ["Platform Engineer"], "is_old": false })
    );
    Ok(())
}

#[tokio::test]
async fn r4_21_a_reply_gives_8_titles_at_most_and_none_with_markup() -> Outcome {
    let many: Vec<String> = (0..500)
        .map(|number| format!("Engineer {number}"))
        .collect();
    let fake = FakeLlm::start().await?;
    fake.script(streamed(&json!({ "titles": many }).to_string()));
    let hostile = [
        "<script>alert(1)</script>",
        "Pilot\u{0}",
        "",
        "42",
        &"a".repeat(101),
        "Pilot",
        " pilot ",
    ];
    fake.script(streamed(&json!({ "titles": hostile }).to_string()));
    let (app, _folder) = connected(&fake).await?;
    let prefs = app.dispatch("titles.from_resume", json!({})).await?;
    assert_eq!(prefs["titles"], json!(many[..8]));
    let prefs = app.dispatch("titles.from_resume", json!({})).await?;
    assert_eq!(prefs["suggested"]["titles"], json!(["Pilot"]));
    Ok(())
}

#[tokio::test]
async fn r4_21_a_reply_that_is_no_list_of_titles_keeps_nothing() -> Outcome {
    let fake = FakeLlm::start().await?;
    let replies = [
        "Here are some titles: Pilot, Baker",
        "[\"Pilot\"]",
        "{\"titles\": \"Pilot\"}",
        "{\"titles\": [1, 2]}",
        "{\"titles\": [",
        "} {",
        "{\"titles\": []}",
        "{\"titles\": [\"<b>Pilot</b>\"]}",
    ];
    for reply in replies {
        fake.script(streamed(reply));
    }
    let (app, _folder) = connected(&fake).await?;
    for reply in replies {
        let answer = code(&app, "titles.from_resume", json!({})).await;
        assert_eq!(answer, Ok(ErrorCode::TitlesUnparseable), "{reply}");
    }
    let prefs = app.dispatch("prefs.get", json!({})).await?;
    assert_eq!(
        (&prefs["titles"], &prefs["suggested"]),
        (&json!([]), &Value::Null)
    );
    Ok(())
}

#[tokio::test]
async fn r4_21_a_call_that_fails_or_cannot_start_says_why() -> Outcome {
    let app = start(ACTIONS)?;
    let answer = code(&app, "titles.from_resume", json!({})).await;
    assert_eq!(answer, Ok(ErrorCode::NoResume));
    save_resume(&app, "# Asha Raman").await?;
    let answer = code(&app, "titles.from_resume", json!({})).await;
    assert_eq!(answer, Ok(ErrorCode::NoModel));

    let fake = FakeLlm::start().await?;
    fake.script(
        Reply::new(401, &[])
            .chunk(r#"{"error":{"code":401,"message":"No auth credentials found"}}"#),
    );
    let (app, _folder) = connected(&fake).await?;
    let answer = code(&app, "titles.from_resume", json!({})).await;
    assert_eq!(answer, Ok(ErrorCode::AuthFailed));
    Ok(())
}

#[tokio::test]
async fn r4_9_the_title_picker_finds_a_title_by_its_start_a_word_and_any_spacing() -> Outcome {
    let app = start(ACTIONS)?;
    for (typed, has) in [
        ("softw", "Software Engineer"),
        ("back end dev", "Back End Developer"),
        ("backend", "Back End Developer"),
        ("reliability", "Site Reliability Engineer"),
    ] {
        let found = app
            .dispatch("titles.suggest", json!({ "text": typed }))
            .await?;
        let titles = found["titles"].as_array().ok_or("no titles")?;
        assert!(
            titles.len() <= 8 && titles.contains(&json!(has)),
            "{typed}: {found}"
        );
    }
    for typed in ["", "s", "zzzzz", "<script>"] {
        let found = app
            .dispatch("titles.suggest", json!({ "text": typed }))
            .await?;
        assert_eq!(found, json!({ "titles": [] }), "{typed}");
    }
    Ok(())
}
