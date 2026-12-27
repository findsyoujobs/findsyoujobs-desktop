//! 1 press of "Score now" while a scan goes on: the jobs that the scan adds join the run.

use std::collections::VecDeque;

use findsyoujobs_fake_llm::{FakeLlm, Received};

use super::model::{connect_to, streamed};
use super::*;

const RECENT: &str = "2026-12-20T00:00:00Z";
const OLDER: &str = "2026-11-20T00:00:00Z";
const REPLY: &str = "===SCORE===\n80\n===REASONS===\n- fit | You ran one | \"billing service\"\n===BREAKDOWN===\nBackend\n";
/// The app's own note once it has read the first of the 2 boards.
const HALF: &str = "1/2/";

struct Rig {
    app: App,
    fake: FakeLlm,
    /// Lets the second board answer.
    bell: Arc<Notify>,
    scan: Value,
}

fn title(request: &Received) -> String {
    let body = request.json().unwrap_or_default();
    let text = body["messages"][1]["content"].as_str().unwrap_or_default();
    let line = text.lines().find_map(|line| line.strip_prefix("Title: "));
    line.unwrap_or_default().to_owned()
}

/// The score of a job, or no score at all for one whose title says "Broken".
fn answer(request: &Received) -> findsyoujobs_fake_llm::Reply {
    let is_broken = title(request).starts_with("Broken");
    streamed(if is_broken {
        "I can't score this."
    } else {
        REPLY
    })
}

/// Many jobs of 1 board, the newest first.
fn jobs(from: u32, name: &str, number: u32, published: &str) -> Vec<Value> {
    (0..number)
        .map(|at| greenhouse_job(from + at, &format!("{name} {at}"), "Pune", published))
        .collect()
}

fn on_lever(id: &str, title: &str, place: &str, days: i64) -> Value {
    lever_job(id, title, place, NOW - days * DAY)
}

impl Rig {
    /// A scan that has read `first` and waits for the second board, whose jobs are `second`.
    async fn scanning(first: &[Value], second: &[Value]) -> Result<Self, Box<dyn Error>> {
        let boards = Boards::default();
        boards.list(GREENHOUSE_API, first);
        let bell = Arc::new(Notify::new());
        let page = Page::After(bell.clone(), json!(second).to_string());
        boards.set(LEVER_API, page);
        let app = App::open(boards).await?;
        let pune = json!([{ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" }]);
        app.call("prefs.save", json!({ "places": pune })).await?;
        app.follow(&[GREENHOUSE, LEVER]).await?;
        let fake = FakeLlm::start().await?;
        fake.otherwise(answer);
        connect_to(&fake, &app.ctx).await?;
        for kind in ["extract", "mail"] {
            app.call("llm.routes.set", json!({ "kind": kind })).await?;
        }
        app.call("settings.update", json!({ "scoring_cap": 1 }))
            .await?;
        let resume =
            json!({ "markdown": "# Asha", "source_format": "typed", "source_filename": null });
        app.call("resume.save", resume).await?;
        let scan = app.call("scan.run", json!({})).await?["id"].clone();
        let rig = Self {
            app,
            fake,
            bell,
            scan,
        };
        rig.has_read_1_board().await?;
        Ok(rig)
    }

    async fn has_read_1_board(&self) -> Outcome {
        let is_there = |scan: &Value| {
            let note = scan["progress_note"].as_str();
            note.is_some_and(|note| note.starts_with(HALF))
        };
        self.until("operations.list", json!({ "kind": "scan" }), |list| {
            is_there(&list["operations"][0])
        })
        .await
        .map(drop)
    }

    /// Asks after each event, until `is_there` says so.
    async fn until(
        &self,
        action: &str,
        input: Value,
        is_there: impl Fn(&Value) -> bool,
    ) -> Result<Value, Box<dyn Error>> {
        let mut events = self.app.ctx.events.subscribe();
        let clock = Clock::start(0);
        loop {
            let answer = self.app.call(action, input.clone()).await?;
            if is_there(&answer) {
                return Ok(answer);
            }
            let heard = clock.within(HANGS, events.recv()).await;
            heard.map_err(|late| format!("{late}, and {action} says {answer}"))??;
        }
    }

    async fn status(&self, is_there: impl Fn(&Value) -> bool) -> Result<Value, Box<dyn Error>> {
        self.until("scoring.status", json!({}), is_there).await
    }

    async fn to_score(&self) -> Result<Value, Box<dyn Error>> {
        Ok(self.app.call("jobs.list", json!({})).await?["to_score"].clone())
    }

    async fn press(&self) -> Result<Value, Box<dyn Error>> {
        let most = self.to_score().await?;
        let input = json!({ "jobs": {}, "most": most });
        Ok(self.app.call("scoring.run", input).await?)
    }

    async fn scan_ends(&self) -> Result<Value, Box<dyn Error>> {
        let id = json!({ "id": self.scan });
        self.until("operations.get", id, |scan| !scan["finished_at"].is_null())
            .await
    }

    fn asked(&self) -> VecDeque<String> {
        self.fake.requests().iter().map(title).collect()
    }
}

#[tokio::test]
async fn r6_26_1_press_scores_the_jobs_in_sight_and_those_that_the_scan_adds() -> Outcome {
    let mut first = jobs(1, "Recent", 10, RECENT);
    first.extend(jobs(100, "Older", 40, OLDER));
    let second = [
        on_lever("u", "Unclear", "Koregaon Heights", 1),
        on_lever("a", "Added 0", "Pune", 1),
        on_lever("b", "Added 1", "Pune", 2),
        on_lever("c", "Added 2", "Pune", 3),
        on_lever("d", "Added 3", "Pune", 4),
        on_lever("e", "Added 4", "Pune", 5),
        on_lever("f", "Added older", "Pune", 40),
        on_lever("g", "Elsewhere", "Berlin, Germany", 1),
    ];
    let rig = Rig::scanning(&first, &second).await?;
    assert_eq!(rig.to_score().await?, 10);
    rig.press().await?;
    let waits = rig.status(|status| status["run"]["scored"] == 10).await?;
    assert_eq!(
        waits["run"],
        json!({ "scored": 10, "total": 10, "waits_for": null, "follows_scan": true }),
        "the run waits for the scan"
    );
    rig.bell.notify_one();
    let ended = rig.status(|status| status["run"].is_null()).await?;
    assert_eq!(ended["ended"], Value::Null);
    let asked = rig.asked();
    let added: Vec<_> = asked.iter().skip(10).map(String::as_str).collect();
    assert_eq!(
        added,
        [
            "Added 0", "Added 1", "Added 2", "Added 3", "Added 4", "Unclear"
        ],
        "each job once, the sure places first, and no older or left-out one"
    );
    assert_eq!(rig.scan_ends().await?["state"], "succeeded");
    assert_eq!(rig.to_score().await?, 0);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_run_that_follows_a_scan_goes_on_with_it_after_a_quit() -> Outcome {
    let second = [on_lever("a", "Added", "Pune", 1)];
    let rig = Rig::scanning(&jobs(1, "Recent", 2, RECENT), &second).await?;
    rig.press().await?;
    rig.status(|status| status["run"]["scored"] == 2).await?;
    let app = rig.app.restarted(NOW).await?;
    connect_to(&rig.fake, &app.ctx).await?;
    let newest = json!({ "kind": "scan", "limit": 1 });
    let again = app.call("operations.list", newest).await?;
    let scan = again["operations"][0]["id"].clone();
    assert_ne!(scan, rig.scan);
    let rig = Rig { app, scan, ..rig };
    rig.has_read_1_board().await?;
    let status = rig.app.call("scoring.status", json!({})).await?;
    assert_eq!(status["run"]["follows_scan"], true);
    rig.bell.notify_waiters();
    rig.status(|status| status["run"].is_null()).await?;
    assert_eq!(rig.asked(), ["Recent 0", "Recent 1", "Added"]);
    Ok(())
}

#[tokio::test]
async fn r6_26_stop_ends_the_run_for_the_jobs_that_the_scan_still_adds() -> Outcome {
    let second = [on_lever("a", "Added", "Pune", 1)];
    let rig = Rig::scanning(&jobs(1, "Recent", 1, RECENT), &second).await?;
    rig.press().await?;
    rig.status(|status| status["run"]["scored"] == 1).await?;
    let stopped = rig.app.call("scoring.stop", json!({})).await?;
    assert_eq!(stopped["run"], Value::Null);
    assert_eq!(stopped["ended"], Value::Null, "no job of the run is left");
    rig.bell.notify_one();
    rig.scan_ends().await?;
    assert_eq!(rig.asked(), ["Recent 0"]);
    assert_eq!(rig.to_score().await?, 1);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_job_that_failed_is_not_asked_for_again_while_the_scan_goes_on() -> Outcome {
    let second = [on_lever("a", "Added", "Pune", 1)];
    let rig = Rig::scanning(&jobs(1, "Broken", 1, RECENT), &second).await?;
    rig.press().await?;
    let has_failed = |list: &Value| list["jobs"][0]["has_score_failed"] == true;
    rig.until("jobs.list", json!({}), has_failed).await?;
    let run = &rig.app.call("scoring.status", json!({})).await?["run"];
    assert_eq!((&run["scored"], &run["total"]), (&json!(0), &json!(1)));
    rig.bell.notify_one();
    let ended = rig.status(|status| status["run"].is_null()).await?;
    assert_eq!(rig.asked(), ["Broken 0", "Added"]);
    assert_eq!(
        ended["ended"],
        json!({ "scored": 1, "left": 1, "by": null })
    );
    Ok(())
}

#[tokio::test]
async fn r6_26_an_error_that_fails_every_call_ends_the_run_and_the_scan_adds_nothing_to_it()
-> Outcome {
    let second = [on_lever("a", "Added", "Pune", 1)];
    let rig = Rig::scanning(&jobs(1, "Recent", 3, RECENT), &second).await?;
    let secrets = &rig.app.ctx.secrets;
    secrets.delete("llm/openrouter".to_owned()).await?;
    rig.press().await?;
    let stopped = rig.status(|status| status["run"].is_null()).await?;
    assert_eq!(stopped["stopped_by"], "key_missing");
    assert_eq!(
        stopped["ended"],
        json!({ "scored": 0, "left": 3, "by": null })
    );
    rig.bell.notify_one();
    rig.scan_ends().await?;
    let still = rig.app.call("scoring.status", json!({})).await?;
    assert_eq!(still, stopped);
    assert_eq!(rig.to_score().await?, 4);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_scan_that_starts_after_the_press_adds_nothing_to_the_run() -> Outcome {
    let second = [on_lever("a", "Added", "Pune", 1)];
    let rig = Rig::scanning(&jobs(1, "Recent", 1, RECENT), &second).await?;
    rig.press().await?;
    rig.bell.notify_one();
    rig.status(|status| status["run"].is_null()).await?;
    let third = [
        on_lever("a", "Added", "Pune", 1),
        on_lever("b", "Late", "Pune", 1),
    ];
    rig.app.boards.list(LEVER_API, &third);
    rig.app.scan().await?;
    assert_eq!(rig.asked(), ["Recent 0", "Added"]);
    assert_eq!(rig.to_score().await?, 1);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_score_that_the_user_asks_for_joins_the_run_that_waits_for_the_scan() -> Outcome {
    let mut first = jobs(1, "Recent", 1, RECENT);
    first.extend(jobs(9, "Older", 1, OLDER));
    let rig = Rig::scanning(&first, &[]).await?;
    rig.press().await?;
    rig.status(|status| status["run"]["scored"] == 1).await?;
    let older = rig.app.jobs(json!({ "search": "older" })).await?;
    let id = older[0]["id"].clone();
    rig.app.call("scoring.rescore", json!({ "id": id })).await?;
    let both = rig.status(|status| status["run"]["scored"] == 2).await?;
    assert_eq!(both["run"]["total"], 2);
    assert_eq!(both["run"]["follows_scan"], true);
    Ok(())
}
