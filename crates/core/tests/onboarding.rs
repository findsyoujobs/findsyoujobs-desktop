mod common;
#[path = "common/model.rs"]
mod model;
#[path = "common/site.rs"]
mod site;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::{Started, context, start};
use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_sources::title::title_words;
use findsyoujobs_store::Store;
use model::{connect_to, streamed, streamed_after};
use serde_json::{Value, json};
use site::a_site;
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

/// An app that runs its queue, on `folder`.
async fn running(folder: &Path, secrets: Secrets) -> Result<(Dispatcher, Ctx), Box<dyn Error>> {
    let store = Arc::new(Store::open(folder)?);
    let ctx = Ctx::new(folder.to_owned(), store, Arc::new(Clock::start(0)))?;
    let ctx = Ctx { secrets, ..ctx };
    ctx.runner.recover().await?;
    tokio::spawn(dispatch_loop(ctx.clone()));
    Ok((Dispatcher::start(ACTIONS, || ctx.clone())?, ctx))
}

/// The preferences once every call for titles ended.
async fn settled(app: &Dispatcher, ctx: &Ctx) -> Result<Value, Box<dyn Error>> {
    once_ended(app, ctx, "titles").await
}

/// The preferences once every operation of `kind` ended.
async fn once_ended(app: &Dispatcher, ctx: &Ctx, kind: &str) -> Result<Value, Box<dyn Error>> {
    let wait = async {
        loop {
            let mut events = ctx.events.subscribe();
            let open = json!({ "kind": kind, "states": ["queued", "running"] });
            if app.dispatch("operations.list", open).await?["total"] == 0 {
                return Ok(app.dispatch("prefs.get", json!({})).await?);
            }
            events.recv().await?;
        }
    };
    let limit = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(limit, wait).await?
}

/// Asks for titles the way the button does, and waits for the end of the call.
async fn suggested(app: &Dispatcher, ctx: &Ctx) -> Result<Value, Box<dyn Error>> {
    app.dispatch("titles.from_resume", json!({})).await?;
    settled(app, ctx).await
}

/// An app whose model is `fake`, with a kept resume, after the call the app makes by itself.
async fn connected(fake: &FakeLlm) -> Result<(Dispatcher, Ctx, TempDir), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let (app, ctx) = running(folder.path(), Secrets::in_memory()?).await?;
    connect_to(fake, &ctx).await?;
    save_resume(&app, "# Asha Raman\n\nBackend engineer").await?;
    settled(&app, &ctx).await?;
    Ok((app, ctx, folder))
}

async fn scans(app: &Dispatcher) -> Result<Value, CoreError> {
    let asked = app.dispatch("operations.list", json!({ "kind": "scan" }));
    Ok(asked.await?["total"].take())
}

#[tokio::test]
async fn r4_18_r4_29_a_new_user_goes_through_every_step_and_never_comes_back() -> Outcome {
    for site in [Some("Peoplesite"), None] {
        let (ctx, _folder) = context()?;
        let people = site.map(|_| a_site());
        let app = Dispatcher::start(ACTIONS, || Ctx { people, ..ctx })?;
        let state = app.dispatch("onboarding.state", json!({})).await?;
        assert_eq!(state, json!({ "step": "language", "site": site }));
        assert_eq!(complete(&app, "language").await?, "model");
        assert_eq!(complete(&app, "model").await?, "resume");
        save_resume(&app, "# Asha Raman").await?;
        assert_eq!(complete(&app, "resume").await?, "wanted");
        app.dispatch("prefs.save", json!({ "titles": ["Pilot"] }))
            .await?;
        assert_eq!(complete(&app, "wanted").await?, "chrome");
        assert_eq!(complete(&app, "chrome").await?, "mailbox");
        if site.is_some() {
            assert_eq!(complete(&app, "mailbox").await?, "people");
            assert_eq!(complete(&app, "people").await?, "autopilot");
        } else {
            assert_eq!(complete(&app, "mailbox").await?, "autopilot");
        }
        assert_eq!(scans(&app).await?, 0, "a scan before the last step");
        assert_eq!(complete(&app, "autopilot").await?, "done");
        assert_eq!(scans(&app).await?, 1, "{site:?}");
        let again = app.dispatch("onboarding.complete", json!({ "step": "language" }));
        assert_eq!(again.await?, json!({ "step": "done", "site": site }));
        assert_eq!(scans(&app).await?, 1, "{site:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r4_18_a_step_out_of_order_is_refused_and_a_completed_one_changes_nothing() -> Outcome {
    let app = start(ACTIONS)?;
    for step in [
        "model",
        "resume",
        "wanted",
        "chrome",
        "mailbox",
        "people",
        "autopilot",
        "done",
        "payment",
    ] {
        let refused = code(&app, "onboarding.complete", json!({ "step": step })).await;
        assert_eq!(refused, Ok(ErrorCode::InvalidInput), "{step}");
    }
    complete(&app, "language").await?;
    assert_eq!(complete(&app, "language").await?, "model");
    let state = app.dispatch("onboarding.state", json!({})).await?;
    assert_eq!(state["step"], "model");
    Ok(())
}

#[tokio::test]
async fn r4_18_the_resume_step_needs_a_resume_and_the_search_keeps_a_title_from_then_on() -> Outcome
{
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
    for step in ["wanted", "chrome", "mailbox"] {
        complete(&app, step).await?;
        let emptied = code(&app, "prefs.save", json!({ "titles": [" "] })).await;
        assert_eq!(emptied, Ok(ErrorCode::NoTitle), "after {step}");
    }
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
    assert_eq!(state["step"], "model");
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
        "titles_call": null,
        "scan_every": "day",
    });
    assert_eq!(app.dispatch("prefs.get", json!({})).await?, expected);
    for (patch, field, after) in [
        (
            json!({ "titles": [
                "  Backend   Engineer ", "backend engineer", "", "SRE",
                "Back-End Engineer", "Site Reliability Engineer", "C# Engineer", "C++ Engineer",
            ] }),
            "titles",
            json!(["Backend Engineer", "SRE", "C# Engineer", "C++ Engineer"]),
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
        (json!({ "scan_every": "hour" }), "scan_every", json!("hour")),
        (
            json!({ "exclude_companies": ["Acme", "acme", "HR", "Human Resources"] }),
            "exclude_companies",
            json!(["Acme", "HR", "Human Resources"]),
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
async fn r4_10_the_places_are_the_users_country_until_they_pick_some() -> Outcome {
    let app = start(ACTIONS)?;
    let set = |country: &str| app.dispatch("settings.update", json!({ "country": country }));
    let places = async || -> Result<Value, Box<dyn Error>> {
        Ok(app.dispatch("prefs.get", json!({})).await?["places"].take())
    };
    let country =
        |id: u32, label: &str| json!({ "geonames_id": id, "label": label, "kind": "country" });
    let (india, germany) = (country(1_269_750, "India"), country(2_921_044, "Germany"));
    assert_eq!(places().await?, json!([]));
    set("IN").await?;
    assert_eq!(places().await?, json!([india]));
    app.dispatch("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    set("DE").await?;
    assert_eq!(places().await?, json!([germany]));

    app.dispatch("prefs.save", json!({ "places": [germany, india] }))
        .await?;
    set("US").await?;
    assert_eq!(places().await?, json!([germany, india]));
    app.dispatch("prefs.save", json!({ "places": [] })).await?;
    assert_eq!(places().await?, json!([]));
    Ok(())
}

#[tokio::test]
async fn r4_12_a_text_that_lists_places_is_each_of_them_and_a_name_the_user_has_adds_none()
-> Outcome {
    let pune = "Pune, Maharashtra, India";
    let mumbai = "Mumbai, Maharashtra, India";
    let bengaluru = "Bengaluru, Karnataka, India";
    for (typed, labels) in [
        ("Pune or Mumbai", vec![pune, mumbai]),
        ("Pune, Mumbai", vec![pune, mumbai]),
        ("Pune and Bombay; Bangalore", vec![pune, mumbai, bengaluru]),
        ("Pune / Remote", vec![pune, "Remote"]),
        ("Bengaluru, Pune, India", vec![bengaluru, pune]),
        (
            "Berlin, Germany or Pune",
            vec!["Berlin, State of Berlin, Germany", pune],
        ),
        (
            "London, Ontario or Pune",
            vec!["London, Ontario, Canada", pune],
        ),
        ("Pune, India", vec!["Pune, India"]),
        ("Trinidad and Tobago", vec!["Trinidad and Tobago"]),
        ("Pune or Narnia", vec!["Pune or Narnia"]),
        ("Koregaon Park", vec!["Koregaon Park"]),
        ("New Delhi or Pune", vec!["New Delhi, Delhi, India", pune]),
    ] {
        let app = start(ACTIONS)?;
        let place = json!({ "geonames_id": null, "label": typed, "kind": "typed" });
        let saved = app
            .dispatch("prefs.save", json!({ "places": [place] }))
            .await?;
        let saved: Vec<&str> = saved["places"]
            .as_array()
            .ok_or("no places")?
            .iter()
            .filter_map(|place| place["label"].as_str())
            .collect();
        assert_eq!(saved, labels, "{typed}");
    }
    let app = start(ACTIONS)?;
    let listed = json!({ "geonames_id": 1_277_333, "label": bengaluru, "kind": "city" });
    for typed in ["Bangalore", "bengaluru, india", "Bengaluru or Pune"] {
        let place = json!({ "geonames_id": null, "label": typed, "kind": "typed" });
        let saved = app
            .dispatch("prefs.save", json!({ "places": [listed, place] }))
            .await?;
        assert_eq!(saved["places"][0], listed, "{typed}");
        let more = usize::from(typed.contains("Pune"));
        assert_eq!(
            saved["places"].as_array().map(Vec::len),
            Some(1 + more),
            "{typed}"
        );
    }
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
async fn r4_21_a_kept_resume_gets_its_titles_from_1_call_the_app_makes_by_itself() -> Outcome {
    let fake = FakeLlm::start().await?;
    fake.script(streamed(
        "```json\n{\"titles\": [\"Backend Engineer\", \"Site Reliability Engineer\"]}\n```",
    ));
    let (app, ctx, _folder) = connected(&fake).await?;
    let prefs = settled(&app, &ctx).await?;
    let titles = json!(["Backend Engineer", "Site Reliability Engineer"]);
    assert_eq!(prefs["titles"], titles);
    assert_eq!(
        prefs["suggested"],
        json!({ "titles": titles, "is_old": false })
    );
    let call = &prefs["titles_call"];
    assert_eq!(
        (&call["state"], &call["error_code"]),
        (&json!("succeeded"), &Value::Null)
    );
    assert_eq!(
        (&call["cost_usd"], &call["cost_source"]),
        (&json!(0.0004), &json!("provider"))
    );
    assert_eq!(fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn r4_21_the_app_asks_once_for_each_resume_whenever_a_model_is_first_connected() -> Outcome {
    let fake = FakeLlm::start().await?;
    fake.otherwise(|_| streamed("{\"titles\": [\"Pilot\"]}"));
    let folder = TempDir::new()?;
    let secrets = Secrets::in_memory()?;
    let (app, ctx) = running(folder.path(), secrets.clone()).await?;
    save_resume(&app, "# Asha Raman\n\nBackend engineer").await?;
    let prefs = settled(&app, &ctx).await?;
    assert_eq!(prefs["titles_call"], Value::Null);
    assert_eq!(fake.requests().len(), 0, "with no model");

    connect_to(&fake, &ctx).await?;
    assert_eq!(settled(&app, &ctx).await?["titles"], json!(["Pilot"]));
    assert_eq!(fake.requests().len(), 1, "after the connection");

    connect_to(&fake, &ctx).await?;
    app.dispatch(
        "llm.routes.set",
        json!({ "kind": "extract", "provider": "openrouter", "model": "open/large" }),
    )
    .await?;
    settled(&app, &ctx).await?;
    ctx.store.close()?;
    let (app, ctx) = running(folder.path(), secrets).await?;
    settled(&app, &ctx).await?;
    assert_eq!(fake.requests().len(), 1, "on opening the step again");

    let edit = json!({
        "markdown": "# Asha Raman\n\nBackend engineer in Pune",
        "source_format": "typed",
        "is_edit": true,
    });
    app.dispatch("resume.save", edit).await?;
    let prefs = settled(&app, &ctx).await?;
    assert_eq!(prefs["suggested"]["is_old"], true);
    assert_eq!(fake.requests().len(), 1, "after an edit");

    save_resume(&app, "# Asha Raman\n\nPlatform engineer").await?;
    let prefs = settled(&app, &ctx).await?;
    assert_eq!(prefs["suggested"]["is_old"], false);
    assert_eq!(fake.requests().len(), 2, "after the resume is replaced");
    Ok(())
}

#[tokio::test]
async fn r4_21_a_model_picked_after_its_provider_starts_the_call() -> Outcome {
    let fake = FakeLlm::start().await?;
    fake.script(streamed("{\"titles\": [\"Pilot\"]}"));
    let folder = TempDir::new()?;
    let (app, ctx) = running(folder.path(), Secrets::in_memory()?).await?;
    save_resume(&app, "# Asha Raman").await?;
    let local = json!({ "provider": "local", "base_url": fake.url() });
    app.dispatch("llm.providers.connect", local).await?;
    assert_eq!(settled(&app, &ctx).await?["titles_call"], Value::Null);
    let route = json!({ "kind": "extract", "provider": "local", "model": "small" });
    app.dispatch("llm.routes.set", route).await?;
    let prefs = settled(&app, &ctx).await?;
    assert_eq!(prefs["titles"], json!(["Pilot"]));
    assert_eq!(prefs["titles_call"]["cost_source"], "local");
    assert_eq!(fake.requests().len(), 1);
    Ok(())
}

/// A model on this computer has a name only once a test worked, and then it does the work like any other.
#[tokio::test]
async fn r4_21_a_first_test_that_finds_a_local_model_starts_the_call() -> Outcome {
    let fake = FakeLlm::start().await?;
    let list = Reply::new(200, &[("content-type", "application/json")]);
    fake.script(list.chunk(r#"{"data":[{"id":"qwen"}]}"#));
    fake.script(streamed("OK"));
    fake.script(streamed("{\"titles\": [\"Pilot\"]}"));
    let folder = TempDir::new()?;
    let (app, ctx) = running(folder.path(), Secrets::in_memory()?).await?;
    save_resume(&app, "# Asha Raman").await?;
    let local = json!({ "provider": "local", "base_url": fake.url() });
    app.dispatch("llm.providers.connect", local).await?;
    app.dispatch("llm.providers.test", json!({ "provider": "local" }))
        .await?;
    once_ended(&app, &ctx, "llm_test").await?;
    let prefs = settled(&app, &ctx).await?;
    assert_eq!(prefs["titles"], json!(["Pilot"]), "{prefs}");
    let jobs = app.dispatch("scoring.status", json!({})).await?;
    assert_eq!(jobs["missing"], Value::Null, "{jobs}");
    Ok(())
}

/// Whether the routes say that a kept resume waits for its first model.
async fn waits(app: &Dispatcher) -> Result<Value, Box<dyn Error>> {
    let mut routes = app.dispatch("llm.routes.get", json!({})).await?;
    Ok(routes["resume_waits"].take())
}

#[tokio::test]
async fn r4_21_the_routes_say_if_the_next_model_reads_the_resume() -> Outcome {
    let fake = FakeLlm::start().await?;
    fake.otherwise(|_| streamed("{\"titles\": [\"Pilot\"]}"));
    let folder = TempDir::new()?;
    let (app, ctx) = running(folder.path(), Secrets::in_memory()?).await?;
    assert_eq!(waits(&app).await?, false, "with no resume");
    save_resume(&app, "# Asha Raman").await?;
    assert_eq!(waits(&app).await?, true, "with a resume and no model");

    let local = json!({ "provider": "local", "base_url": fake.url() });
    app.dispatch("llm.providers.connect", local).await?;
    assert_eq!(waits(&app).await?, true, "a provider with no model");
    let all = json!({ "provider": "local", "model": "small" });
    let routes = app.dispatch("llm.routes.set_all", all).await?;
    assert_eq!(routes["resume_waits"], false, "the call is queued");
    settled(&app, &ctx).await?;

    save_resume(&app, "# Asha Raman\n\nPlatform engineer").await?;
    assert_eq!(waits(&app).await?, false, "a model reads a new one at once");
    settled(&app, &ctx).await?;
    let local = json!({ "provider": "local" });
    app.dispatch("llm.providers.disconnect", local).await?;
    assert_eq!(waits(&app).await?, false, "a model read it before");
    save_resume(&app, "# Asha Raman\n\nPilot").await?;
    assert_eq!(waits(&app).await?, true, "a new one with no model");
    connect_to(&fake, &ctx).await?;
    assert_eq!(waits(&app).await?, false, "the first provider got the work");
    settled(&app, &ctx).await?;
    assert_eq!(fake.requests().len(), 3);
    Ok(())
}

#[tokio::test]
async fn r4_21_a_resume_replaced_during_the_call_gets_its_own_titles_and_not_the_old_ones()
-> Outcome {
    let fake = FakeLlm::start().await?;
    let (reply, reached, go) = Reply::stream().hold();
    fake.script(streamed_after(reply, "{\"titles\": [\"Pilot\"]}"));
    fake.script(streamed("{\"titles\": [\"Baker\"]}"));
    let folder = TempDir::new()?;
    let (app, ctx) = running(folder.path(), Secrets::in_memory()?).await?;
    connect_to(&fake, &ctx).await?;
    save_resume(&app, "# Asha Raman\n\nPilot").await?;
    reached.await?;
    save_resume(&app, "# Asha Raman\n\nBaker").await?;
    go.send(()).map_err(|()| "the server let go of the reply")?;
    let prefs = settled(&app, &ctx).await?;
    assert_eq!(prefs["titles"], json!(["Baker"]));
    assert_eq!(prefs["suggested"]["titles"], json!(["Baker"]));
    Ok(())
}

#[tokio::test]
async fn r4_21_a_second_suggestion_leaves_the_users_titles_alone() -> Outcome {
    let fake = FakeLlm::start().await?;
    fake.script(streamed("{\"titles\": [\"Backend Engineer\", \"SRE\"]}"));
    fake.script(streamed(
        "{\"titles\": [\"Platform Engineer\", \"Site Reliability Engineer\"]}",
    ));
    let (app, ctx, _folder) = connected(&fake).await?;
    app.dispatch("prefs.save", json!({ "titles": ["SRE"] }))
        .await?;
    let prefs = suggested(&app, &ctx).await?;
    assert_eq!(prefs["titles"], json!(["SRE"]));
    assert_eq!(
        prefs["suggested"],
        json!({ "titles": ["Platform Engineer", "SRE"], "is_old": false })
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
    let (app, ctx, _folder) = connected(&fake).await?;
    let prefs = settled(&app, &ctx).await?;
    assert_eq!(prefs["titles"], json!(many[..8]));
    let prefs = suggested(&app, &ctx).await?;
    assert_eq!(prefs["suggested"]["titles"], json!(["Pilot"]));
    Ok(())
}

#[tokio::test]
async fn r4_21_a_reply_that_is_no_list_of_titles_keeps_nothing_and_says_what_it_cost() -> Outcome {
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
    let (app, ctx, _folder) = connected(&fake).await?;
    let mut prefs = settled(&app, &ctx).await?;
    for (asked, reply) in (1..).zip(replies) {
        let call = &prefs["titles_call"];
        assert_eq!(call["error_code"], "titles_unparseable", "{reply}");
        assert_eq!(call["cost_usd"], 0.0004, "{reply}");
        assert_eq!(
            (&prefs["titles"], &prefs["suggested"]),
            (&json!([]), &Value::Null)
        );
        assert_eq!(fake.requests().len(), asked, "{reply}");
        if asked < replies.len() {
            prefs = suggested(&app, &ctx).await?;
        }
    }
    Ok(())
}

#[tokio::test]
async fn r4_21_a_call_that_fails_names_its_cause_and_the_app_does_not_repeat_it() -> Outcome {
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
    let (app, ctx, _folder) = connected(&fake).await?;
    connect_to(&fake, &ctx).await?;
    let prefs = settled(&app, &ctx).await?;
    let call = &prefs["titles_call"];
    assert_eq!(
        (&call["state"], &call["error_code"]),
        (&json!("failed"), &json!("auth_failed"))
    );
    assert_eq!(prefs["titles"], json!([]));
    assert_eq!(fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn r4_21_an_app_that_quit_during_the_call_says_so_and_does_not_ask_again() -> Outcome {
    let fake = FakeLlm::start().await?;
    let (reply, reached, _go) = Reply::stream().hold();
    fake.script(streamed_after(reply, "{\"titles\": [\"Pilot\"]}"));
    let folder = TempDir::new()?;
    let secrets = Secrets::in_memory()?;
    let (app, ctx) = running(folder.path(), secrets.clone()).await?;
    connect_to(&fake, &ctx).await?;
    save_resume(&app, "# Asha Raman").await?;
    reached.await?;
    ctx.store.close()?;
    let (app, ctx) = running(folder.path(), secrets).await?;
    let prefs = settled(&app, &ctx).await?;
    assert_eq!(prefs["titles_call"]["state"], "interrupted");
    assert_eq!(fake.requests().len(), 1);
    Ok(())
}

async fn suggested_titles(app: &Started, typed: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let found = app
        .dispatch("titles.suggest", json!({ "text": typed }))
        .await?;
    Ok(serde_json::from_value(found["titles"].clone())?)
}

#[tokio::test]
async fn r4_9_the_title_that_most_employers_use_comes_first() -> Outcome {
    let app = start(ACTIONS)?;
    for (typed, first) in [
        ("forward", "Forward Deployed Engineer"),
        ("forward deployed", "Forward Deployed Engineer"),
        ("soft", "Software Engineer"),
        ("software", "Software Engineer"),
        ("SRE", "Site Reliability Engineer"),
        ("AI engineer", "AI Engineer"),
        ("artificial intel", "AI Engineer"),
        ("ML engineer", "Machine Learning Engineer"),
        ("founding engineer", "Founding Engineer"),
        ("chief of staff", "Chief of Staff"),
        ("back e", "Backend Engineer"),
        ("backe", "Backend Engineer"),
        ("Front-End", "Frontend Engineer"),
        ("registered nur", "Registered Nurse"),
        ("  truck  driver ", "Truck Driver"),
        ("RN", "Registered Nurse"),
        ("CNA", "Certified Nursing Assistant"),
        ("CFO", "Chief Financial Officer"),
        ("AE", "Account Executive"),
        ("QA", "QA Engineer"),
    ] {
        let titles = suggested_titles(&app, typed).await?;
        assert_eq!(titles.first().map(String::as_str), Some(first), "{typed}");
        assert!(titles.len() <= 8, "{typed}: {titles:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r4_9_the_first_letters_of_a_title_that_employers_use_find_it() -> Outcome {
    let app = start(ACTIONS)?;
    let titles = suggested_titles(&app, "pm").await?;
    let expected = ["Product Manager", "Program Manager", "Project Manager"];
    assert_eq!(titles.get(..3), Some(&expected.map(str::to_owned)[..]));
    let titles = suggested_titles(&app, "np").await?;
    assert_eq!(
        titles.first().map(String::as_str),
        Some("Nurse Practitioner")
    );
    assert!(
        !titles.contains(&"NBA Player".to_owned()),
        "no employer uses it: {titles:?}"
    );
    Ok(())
}

#[tokio::test]
async fn r4_9_a_slip_in_a_long_word_still_finds_the_title() -> Outcome {
    let app = start(ACTIONS)?;
    for (typed, first) in [
        ("sofware engineer", "Software Engineer"),
        ("softwre eng", "Software Engineer"),
        ("sotware", "Software Engineer"),
        ("sooftware", "Software Engineer"),
        ("sogtware", "Software Engineer"),
        ("accountnat", "Accountant"),
        ("admin assis", "Administrative Assistant"),
        ("maths teacher", "Math Teacher"),
        ("bakre", "Baker"),
    ] {
        let titles = suggested_titles(&app, typed).await?;
        assert_eq!(titles.first().map(String::as_str), Some(first), "{typed}");
    }
    for typed in [
        "sfotwrae",
        "oftware",
        "chfe",
        "zzzzz engineer",
        "accountnat xyz",
    ] {
        assert_eq!(suggested_titles(&app, typed).await?, [""; 0], "{typed}");
    }
    let titles = suggested_titles(&app, "scrum").await?;
    assert!(
        titles.iter().all(|title| title.contains("Scrum")),
        "a word with no slip finds no Scrub Nurse: {titles:?}"
    );
    Ok(())
}

#[tokio::test]
async fn r4_9_a_title_is_found_by_the_start_of_a_word_and_never_by_letters_inside_one() -> Outcome {
    let app = start(ACTIONS)?;
    let titles = suggested_titles(&app, "reliability").await?;
    assert!(titles.contains(&"Site Reliability Engineer".to_owned()));
    let is_start: Vec<_> = titles
        .iter()
        .map(|title| title.starts_with("Reliability"))
        .collect();
    assert!(
        is_start.contains(&true) && is_start.is_sorted_by(|one, next| one >= next),
        "{titles:?}"
    );
    for title in suggested_titles(&app, "SRE").await? {
        assert!(title.contains("Reliability"), "{title}");
    }
    for typed in ["", " ", "s", "zzzzz", "<>", "ngineer"] {
        assert_eq!(suggested_titles(&app, typed).await?, [""; 0], "{typed}");
    }
    Ok(())
}

#[tokio::test]
async fn r4_9_no_suggestion_holds_a_bracket_or_repeats_a_title_in_another_spelling() -> Outcome {
    let app = start(ACTIONS)?;
    for typed in [
        "software engineering",
        "application software",
        "general educational",
        "registered rad",
        "back end",
        "full stack",
        "machine learning",
        "senior",
        "site rel",
    ] {
        let titles = suggested_titles(&app, typed).await?;
        assert!(!titles.is_empty(), "{typed}");
        let mut spelled: Vec<_> = titles.iter().map(|title| title_words(title)).collect();
        spelled.sort();
        spelled.dedup();
        assert_eq!(spelled.len(), titles.len(), "{typed}: {titles:?}");
        assert!(
            !titles
                .iter()
                .any(|title| title.contains(['(', ')', '[', ']'])),
            "{typed}: {titles:?}"
        );
    }
    Ok(())
}
