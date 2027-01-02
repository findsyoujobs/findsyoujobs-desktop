//! The scoring that starts by itself after a scan (`coding-agent/specs/06-scoring.md`, R6.27): real scans, the real
//! queue, and a server that answers as the model would.

use findsyoujobs_core::scoring;
use findsyoujobs_fake_llm::{FakeLlm, Received, Reply};
use tokio::sync::oneshot;

use super::model::{connect_to, streamed, streamed_after};
use super::price::price;
use super::*;

const TODAY: &str = "2026-12-23T20:00:00Z";
const THIS_MORNING: &str = "2026-12-24T06:00:00Z";
const BEFORE: &str = "2026-12-21T20:00:00Z";
const TOO_OLD: &str = "2026-12-08T08:00:00Z";
const REPLY: &str = "===SCORE===\n80\n===REASONS===\n- fit | You ran one | \"billing service\"\n===BREAKDOWN===\nBackend\n";
const DEAREST: &str = "anthropic/claude-fable-5.2";

struct Rig {
    app: App,
    fake: FakeLlm,
}

/// A call that waits at the model until the test lets it go.
struct Held {
    reached: oneshot::Receiver<()>,
    go: oneshot::Sender<()>,
}

/// Waits until the model heard of a call.
async fn heard(reached: oneshot::Receiver<()>) -> Outcome {
    let heard = Clock::start(0).within(HANGS, reached).await;
    Ok(heard.map_err(|late| format!("{late}: the model heard of no call"))??)
}

/// The posting's title in a request to the model, or "OK?" in the test of a connection.
fn title(request: &Received) -> String {
    let body = request.json().unwrap_or_default();
    let text = body["messages"][1]["content"].as_str().unwrap_or_default();
    let line = text.lines().find_map(|line| line.strip_prefix("Title: "));
    line.unwrap_or(text).to_owned()
}

fn jobs(from: u32, name: &str, number: u32, published: &str) -> Vec<Value> {
    let job = |at| greenhouse_job(from + at, &format!("{name} {at}"), "Pune", published);
    (0..number).map(job).collect()
}

fn costing(dollars: f64) -> Reply {
    let text = json!({ "model": DEAREST, "choices": [{ "delta": { "content": REPLY } }] });
    let end = json!({
        "model": DEAREST,
        "choices": [{ "delta": {}, "finish_reason": "stop" }],
        "usage": { "prompt_tokens": 10, "completion_tokens": 10, "cost": dollars },
    });
    Reply::stream().chunk(format!("data: {text}\n\ndata: {end}\n\ndata: [DONE]\n\n"))
}

impl Rig {
    /// An app with a resume and a model that only scores, 1 job at a time, on a board that lists `jobs`.
    async fn with(jobs: &[Value]) -> Result<Self, Box<dyn Error>> {
        let rig = Self::without_a_resume(jobs).await?;
        rig.connects().await?;
        rig.keeps_resume("# Asha").await?;
        Ok(rig)
    }

    async fn without_a_model(jobs: &[Value]) -> Result<Self, Box<dyn Error>> {
        let rig = Self::without_a_resume(jobs).await?;
        rig.keeps_resume("# Asha").await?;
        Ok(rig)
    }

    async fn without_a_resume(jobs: &[Value]) -> Result<Self, Box<dyn Error>> {
        let boards = Boards::default();
        boards.list(GREENHOUSE_API, jobs);
        let app = App::open(boards).await?;
        let fake = FakeLlm::start().await?;
        fake.otherwise(|_| streamed(REPLY));
        app.follow(&[GREENHOUSE]).await?;
        let pune = json!({ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" });
        app.call("prefs.save", json!({ "places": [pune] })).await?;
        app.call("settings.update", json!({ "scoring_cap": 1 }))
            .await?;
        Ok(Self { app, fake })
    }

    async fn connects(&self) -> Outcome {
        connect_to(&self.fake, &self.app.ctx).await?;
        for kind in ["extract", "mail"] {
            self.app
                .call("llm.routes.set", json!({ "kind": kind }))
                .await?;
        }
        Ok(())
    }

    async fn keeps_resume(&self, markdown: &str) -> Outcome {
        let resume =
            json!({ "markdown": markdown, "source_format": "typed", "source_filename": null });
        self.app.call("resume.save", resume).await?;
        Ok(())
    }

    fn watched(self) -> Self {
        tokio::spawn(scoring::watch(self.app.ctx.clone()));
        self
    }

    /// Scans 1 second after the last thing that happened.
    async fn scans(&self) -> Outcome {
        self.app.seam.run(Duration::from_secs(1));
        assert_eq!(last(&self.app.scan().await?, "state"), "succeeded");
        Ok(())
    }

    /// Scans a board that lists these jobs now.
    async fn scans_again(&self, jobs: &[Value]) -> Outcome {
        self.app.boards.list(GREENHOUSE_API, jobs);
        self.scans().await
    }

    /// Quits the app and starts it again with the same keys.
    async fn restarted(self, now: i64) -> Result<Self, Box<dyn Error>> {
        let App {
            ctx: old,
            folder,
            boards,
            server,
            ..
        } = self.app;
        old.store.close()?;
        let (ctx, seam) = core(folder.path(), server.network(), now)?;
        let secrets = old.secrets.clone();
        let app = App::start(folder, boards, server, (Ctx { secrets, ..ctx }, seam)).await?;
        let fake = self.fake;
        Ok(Self { app, fake }.watched())
    }

    /// The next call waits for the test and then gets its score.
    fn holds_a_call(&self) -> Held {
        let (reply, reached, go) = Reply::stream().hold();
        self.fake.script(streamed_after(reply, REPLY));
        Held { reached, go }
    }

    async fn until(&self, is_there: impl Fn(&Value) -> bool) -> Result<Value, Box<dyn Error>> {
        let clock = Clock::start(0);
        loop {
            let mut events = self.app.ctx.events.subscribe();
            let status = self.app.call("scoring.status", json!({})).await?;
            if is_there(&status) {
                return Ok(status);
            }
            let heard = clock.within(HANGS, events.recv()).await;
            let asked = self.asked();
            heard
                .map_err(|late| format!("{late}, the scoring stands at {status}: {asked:?}"))??;
        }
    }

    /// Waits until the model heard of this many jobs and no run goes on.
    async fn has_asked(&self, number: usize) -> Result<Value, Box<dyn Error>> {
        let status = self
            .until(|status| self.asked().len() >= number && status["run"].is_null())
            .await?;
        self.app.quiet().await?;
        assert_eq!(self.asked().len(), number, "{:?}", self.asked());
        Ok(status)
    }

    fn asked(&self) -> Vec<String> {
        self.fake.requests().iter().map(title).collect()
    }

    async fn to_score(&self) -> Result<usize, Box<dyn Error>> {
        let list = self.app.call("jobs.list", json!({})).await?;
        Ok(list["to_score"].as_array().ok_or("no ids")?.len())
    }

    async fn status(&self) -> Result<Value, CoreError> {
        self.app.call("scoring.status", json!({})).await
    }

    /// How many scores wait in the queue.
    async fn waiting(&self) -> Result<Value, CoreError> {
        let input = json!({ "kind": "score", "states": ["queued", "waiting"] });
        Ok(self.app.call("operations.list", input).await?["total"].clone())
    }

    /// How many scores the app ever queued.
    async fn operations(&self) -> Result<Value, CoreError> {
        let input = json!({ "kind": "score" });
        Ok(self.app.call("operations.list", input).await?["total"].clone())
    }

    fn calls_for(&self, name: &str) -> usize {
        let asked = self.asked();
        asked.iter().filter(|title| title.starts_with(name)).count()
    }

    async fn until_running(&self, id: &Value) -> Outcome {
        let mut events = self.app.ctx.events.subscribe();
        while self.app.call("operations.get", json!({ "id": id })).await?["state"] != "running" {
            events.recv().await?;
        }
        Ok(())
    }

    async fn id_of(&self, title: &str) -> Result<Value, Box<dyn Error>> {
        let jobs = self.app.jobs(json!({})).await?;
        let found = jobs.iter().find(|job| job["title"] == title);
        Ok(found.ok_or("no such job")?["id"].clone())
    }
}

#[tokio::test]
async fn r6_27_a_scan_leads_to_a_score_for_each_new_job_with_no_press() -> Outcome {
    let listed = [
        greenhouse_job(1, "Backend Engineer", "Koregaon Heights", THIS_MORNING),
        greenhouse_job(2, "Backend Engineer, Ledger", "Pune", BEFORE),
        greenhouse_job(3, "Senior Backend Engineer, Payments", "Pune", THIS_MORNING),
        greenhouse_job(4, "Back-End Engineer", "Pune", TODAY),
        greenhouse_job(5, "Staff Backend Engineer", "Pune", THIS_MORNING),
    ];
    let rig = Rig::with(&listed).await?.watched();
    let titles = json!({ "titles": ["Backend Engineer", "Payments Engineer"] });
    rig.app.call("prefs.save", titles).await?;
    rig.scans().await?;
    let status = rig.has_asked(5).await?;
    assert_eq!(status["ended"], Value::Null);
    assert_eq!(
        rig.asked(),
        [
            "Back-End Engineer",
            "Staff Backend Engineer",
            "Senior Backend Engineer, Payments",
            "Backend Engineer, Ledger",
            "Backend Engineer",
        ]
    );
    assert_eq!(rig.to_score().await?, 0);
    let list = rig.app.jobs(json!({})).await?;
    assert!(list.iter().all(|job| job["score"] == 80), "{list:?}");
    Ok(())
}

#[tokio::test]
async fn r6_27_at_most_10_jobs_wait_and_those_of_the_next_scan_go_before_the_rest() -> Outcome {
    let mut listed = jobs(1, "First", 30, TODAY);
    let rig = Rig::with(&listed).await?;
    let held = rig.holds_a_call();
    rig.scans().await?;
    let rig = rig.watched();
    heard(held.reached).await?;
    let status = rig.status().await?;
    assert_eq!(status["run"]["left"], 30);
    assert_eq!(status["run"]["total"], 10);
    assert_eq!(rig.waiting().await?, 9);
    listed.extend(jobs(100, "Fresh", 3, THIS_MORNING));
    rig.scans_again(&listed).await?;
    rig.app.quiet().await?;
    assert_eq!(rig.waiting().await?, 9, "the scan queued more");
    assert_eq!(rig.status().await?["run"]["left"], 33);
    held.go.send(()).map_err(|()| "the server let go of it")?;
    rig.has_asked(33).await?;
    let asked = rig.asked();
    let is_first = |title: &String| title.starts_with("First");
    assert!(asked[..10].iter().all(is_first), "{asked:?}");
    assert!(!asked[10..13].iter().any(is_first), "{asked:?}");
    let each: BTreeSet<_> = asked.iter().collect();
    assert_eq!(each.len(), 33, "no job got 2 calls");
    Ok(())
}

#[tokio::test]
async fn r6_27_a_job_that_is_not_new_or_not_in_the_list_gets_no_call() -> Outcome {
    let mut short = greenhouse_job(7, "Short", "Pune", TODAY);
    short["content"] = json!("Apply now.");
    let listed = [
        greenhouse_job(1, "Scored", "Pune", TODAY),
        greenhouse_job(2, "Too old", "Pune", TOO_OLD),
        greenhouse_job(3, "Elsewhere", "Berlin, Germany", TODAY),
        greenhouse_job(4, "Trashed", "Pune", TODAY),
        greenhouse_job(5, "Tracked", "Pune", TODAY),
        greenhouse_job(6, "New", "Pune", TODAY),
        short,
        greenhouse_job(8, "Closed", "Pune", TODAY),
    ];
    let rig = Rig::with(&listed).await?;
    rig.scans().await?;
    let scored = json!({ "id": rig.id_of("Scored").await? });
    let card = rig.app.call("jobs.get", scored.clone()).await?;
    let again = json!({ "id": scored["id"], "price": price(&card) });
    rig.app.call("scoring.rescore", again).await?;
    rig.has_asked(1).await?;
    let more = "I ran the ledger of a bank. ".repeat(20);
    rig.keeps_resume(&format!("# Asha\n\n{more}")).await?;
    let trashed = json!({ "id": rig.id_of("Trashed").await? });
    rig.app.call("jobs.trash", trashed).await?;
    let tracked = json!({ "id": rig.id_of("Tracked").await? });
    let tracked = rig.app.call("jobs.get", tracked).await?;
    let application = json!({
        "title": "Tracked", "company": "Acme", "stage": "applied", "applied_at": NOW,
        "url": tracked["url"], "notes": null,
    });
    rig.app.call("applications.add_manual", application).await?;
    rig.scans_again(&listed[..7]).await?;
    let rig = rig.watched();
    rig.has_asked(2).await?;
    assert_eq!(rig.asked(), ["Scored", "New"]);
    let old = rig.app.call("jobs.get", scored).await?;
    assert_eq!(old["fit"]["out_of_date"], "resume");
    assert_eq!(rig.to_score().await?, 1, "the old score waits for a press");
    Ok(())
}

#[tokio::test]
async fn r6_27_a_model_that_comes_after_the_scan_scores_its_jobs() -> Outcome {
    let rig = Rig::without_a_model(&jobs(1, "New", 3, TODAY)).await?;
    rig.scans().await?;
    let rig = rig.watched();
    rig.app.quiet().await?;
    assert_eq!(rig.status().await?["missing"], "model");
    assert_eq!(rig.operations().await?, 0);
    connect_to(&rig.fake, &rig.app.ctx).await?;
    let is_done = |status: &Value| status["run"].is_null() && rig.calls_for("New") == 3;
    rig.until(is_done).await?;
    assert_eq!(rig.to_score().await?, 0);
    Ok(())
}

#[tokio::test]
async fn r6_27_stop_ends_the_scoring_until_the_next_scan() -> Outcome {
    let rig = Rig::with(&jobs(1, "New", 12, TODAY)).await?;
    let held = rig.holds_a_call();
    rig.scans().await?;
    let rig = rig.watched();
    heard(held.reached).await?;
    rig.app.call("scoring.stop", json!({})).await?;
    let stopped = rig.has_asked(1).await?;
    let ended = json!({ "scored": 0, "left": 12, "error": "cancelled" });
    assert_eq!(stopped["ended"], ended);
    assert_eq!(rig.to_score().await?, 12);
    rig.scans().await?;
    assert_eq!(rig.has_asked(1 + 12).await?["ended"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn r6_27_a_stop_during_a_scan_holds_after_the_end_of_that_scan() -> Outcome {
    let listed = jobs(1, "New", 3, TODAY);
    let rig = Rig::with(&listed).await?;
    let held = rig.holds_a_call();
    rig.scans().await?;
    let rig = rig.watched();
    heard(held.reached).await?;
    let (bell, body) = (Arc::new(Notify::new()), json!({ "jobs": listed }));
    let waits = Page::After(bell.clone(), body.to_string());
    rig.app.boards.set(GREENHOUSE_API, waits);
    let mut events = rig.app.ctx.events.subscribe();
    let scan = rig.app.call("scan.run", json!({})).await?;
    rig.until_running(&scan["id"]).await?;
    rig.app.seam.run(Duration::from_secs(1));
    rig.app.call("scoring.stop", json!({})).await?;
    bell.notify_one();
    ended(&mut events, &scan["id"]).await?;
    rig.has_asked(1).await?;
    rig.scans_again(&listed).await?;
    rig.has_asked(1 + 3).await?;
    Ok(())
}

#[tokio::test]
async fn r6_27_a_job_that_failed_gets_its_next_call_after_the_next_scan_and_none_after_3() -> Outcome
{
    let rig = Rig::with(&jobs(1, "New", 2, TODAY)).await?;
    rig.fake.otherwise(|_| streamed("I can't score this job."));
    let rig = rig.watched();
    for scan in 1..=3 {
        rig.scans().await?;
        let ended = json!({ "scored": 0, "left": 2, "error": "score_unparseable" });
        let status = rig.has_asked(2 * scan).await?;
        if scan < 3 {
            assert_eq!(status["ended"], ended);
        }
    }
    rig.scans().await?;
    rig.has_asked(6).await?;
    assert_eq!(rig.app.call("jobs.list", json!({})).await?["gave_up"], 2);
    Ok(())
}

#[tokio::test]
async fn r6_27_a_rate_limit_leads_to_no_circle_of_calls() -> Outcome {
    let rig = Rig::with(&jobs(1, "New", 1, TODAY)).await?;
    let no = json!({ "error": { "code": 429, "message": "no" } }).to_string();
    rig.fake
        .otherwise(move |_| Reply::new(429, &[]).chunk(no.clone()));
    rig.scans().await?;
    let rig = rig.watched();
    tokio::select! {
        status = rig.until(|status| !status["ended"].is_null()) => {
            assert_eq!(status?["ended"]["error"], "rate_limited");
        }
        () = rig.app.time_passes() => return Err("the clock stopped".into()),
    }
    assert_eq!(rig.asked().len(), 3, "1 job gets 3 tries of 1 call");
    tokio::select! {
        quiet = rig.app.quiet() => quiet?,
        () = rig.app.time_passes() => return Err("the clock stopped".into()),
    }
    assert_eq!(rig.asked().len(), 3);
    assert_eq!(rig.operations().await?, 1);
    Ok(())
}

#[tokio::test]
async fn r6_27_a_failure_of_every_call_stops_the_scoring_until_the_next_scan() -> Outcome {
    let rig = Rig::with(&jobs(1, "New", 12, TODAY)).await?;
    let key = "llm/openrouter".to_owned();
    rig.app.ctx.secrets.delete(key).await?;
    rig.scans().await?;
    let rig = rig.watched();
    let status = rig.until(|status| !status["ended"].is_null()).await?;
    let ended = json!({ "scored": 0, "left": 12, "error": "key_missing" });
    assert_eq!(status["ended"], ended);
    rig.app.quiet().await?;
    assert_eq!(rig.operations().await?, 10, "the next group did not start");
    rig.connects().await?;
    rig.scans().await?;
    rig.has_asked(12).await?;
    Ok(())
}

#[tokio::test]
async fn r6_27_calls_that_all_fail_at_once_stop_the_scoring_too() -> Outcome {
    let rig = Rig::with(&jobs(1, "New", 12, TODAY)).await?;
    let unpriced = json!({ "kind": "score", "provider": "openrouter", "model": "open/small" });
    rig.app.call("llm.routes.set", unpriced).await?;
    let at_once = json!({ "scoring_cap": 20 });
    rig.app.call("settings.update", at_once).await?;
    let key = "llm/openrouter".to_owned();
    rig.app.ctx.secrets.delete(key).await?;
    rig.scans().await?;
    let rig = rig.watched();
    rig.until(|status| !status["ended"].is_null()).await?;
    rig.app.quiet().await?;
    assert_eq!(rig.operations().await?, 10, "the next group started");
    Ok(())
}

#[tokio::test]
async fn r6_27_a_refused_key_still_needs_the_candidate() -> Outcome {
    let rig = Rig::with(&jobs(1, "New", 8, TODAY)).await?;
    let no = json!({ "error": { "code": 401, "message": "no" } }).to_string();
    rig.fake
        .otherwise(move |_| Reply::new(401, &[]).chunk(no.clone()));
    rig.scans().await?;
    let rig = rig.watched();
    let waits = rig
        .until(|status| status["run"]["waits_for"].is_object())
        .await?;
    let hold = &waits["run"]["waits_for"];
    assert_eq!(hold["reason"], "auth_failed");
    assert_eq!(hold["needs_user"], true);
    assert_eq!(
        rig.asked().len(),
        5,
        "5 refused calls in a row stop the rest"
    );
    Ok(())
}

#[tokio::test]
async fn r6_27_a_restart_goes_on_with_the_rest_and_asks_for_no_job_twice() -> Outcome {
    let rig = Rig::with(&jobs(1, "New", 12, TODAY)).await?;
    let held = rig.holds_a_call();
    rig.scans().await?;
    let rig = rig.watched();
    heard(held.reached).await?;
    let rig = rig.restarted(NOW + 60_000).await?;
    rig.has_asked(12).await?;
    let (asked, each) = (
        rig.asked(),
        rig.asked().into_iter().collect::<BTreeSet<_>>(),
    );
    assert_eq!(
        each.len(),
        12,
        "the lost call may have cost money: {asked:?}"
    );
    assert_eq!(rig.to_score().await?, 1);
    rig.scans().await?;
    rig.has_asked(13).await?;
    assert_eq!(rig.asked()[12], asked[0]);
    assert_eq!(rig.to_score().await?, 0);
    Ok(())
}

#[tokio::test]
async fn r6_27_no_new_score_starts_while_a_call_of_the_candidate_runs() -> Outcome {
    let rig = Rig::with(&jobs(1, "New", 3, TODAY)).await?;
    let score = rig.holds_a_call();
    rig.scans().await?;
    let rig = rig.watched();
    heard(score.reached).await?;
    let mine = rig.holds_a_call();
    let openrouter = json!({ "provider": "openrouter" });
    rig.app.call("llm.providers.test", openrouter).await?;
    heard(mine.reached).await?;
    score.go.send(()).map_err(|()| "the server let go of it")?;
    rig.until(|status| status["run"]["scored"] == 1).await?;
    rig.app.quiet().await?;
    assert_eq!(rig.asked().len(), 2, "a score ran beside the test");
    mine.go.send(()).map_err(|()| "the server let go of it")?;
    rig.has_asked(4).await?;
    Ok(())
}

#[tokio::test]
async fn r6_27_a_paid_key_scores_up_to_the_limit_for_a_day_and_goes_on_the_next_day() -> Outcome {
    let rig = Rig::with(&jobs(1, "New", 5, TODAY)).await?;
    let route = json!({ "kind": "score", "provider": "openrouter", "model": DEAREST });
    rig.app.call("llm.routes.set", route).await?;
    let limit = json!({ "spend_limit_day_usd": 0.3 });
    rig.app.call("settings.update", limit).await?;
    rig.fake.otherwise(|_| costing(0.1));
    rig.scans().await?;
    let rig = rig.watched();
    let waits = rig
        .until(|status| status["run"]["waits_for"].is_object())
        .await?;
    let hold = &waits["run"]["waits_for"];
    assert_eq!(hold["reason"], "spend_limit_day");
    assert_eq!(hold["needs_user"], false, "the candidate asked for nothing");
    assert_eq!(waits["run"]["left"], 2);
    assert_eq!(rig.asked().len(), 3);
    let wait = hold["until"].as_i64().ok_or("no end")? - NOW;
    rig.app.seam.run(Duration::from_millis(wait.try_into()?));
    rig.has_asked(5).await?;
    assert_eq!(rig.to_score().await?, 0);
    Ok(())
}

#[tokio::test]
async fn r6_27_the_rest_goes_to_the_model_that_the_user_moves_the_scoring_to() -> Outcome {
    let rig = Rig::with(&jobs(1, "New", 12, TODAY)).await?;
    let held = rig.holds_a_call();
    rig.scans().await?;
    let rig = rig.watched();
    heard(held.reached).await?;
    let route = json!({ "kind": "score", "provider": "openrouter", "model": DEAREST });
    rig.app.call("llm.routes.set", route).await?;
    held.go.send(()).map_err(|()| "the server let go of it")?;
    rig.has_asked(12).await?;
    let requests = rig.fake.requests();
    let models = requests.iter().filter_map(|request| request.json().ok());
    let moved = models.filter(|body| body["model"] == DEAREST).count();
    assert_eq!(moved, 11);
    assert_eq!(rig.to_score().await?, 0);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_press_during_the_first_scan_keeps_its_jobs_and_the_others_follow_by_themselves()
-> Outcome {
    let rig = Rig::with(&jobs(1, "Named", 3, BEFORE)).await?;
    let (bell, added) = (Arc::new(Notify::new()), jobs(50, "Added", 4, THIS_MORNING));
    let added: Vec<_> = (1..)
        .zip(added)
        .map(|(at, job)| {
            lever_job(
                &format!("l{at}"),
                job["title"].as_str().unwrap_or(""),
                "Pune",
                NOW,
            )
        })
        .collect();
    rig.app.follow(&[LEVER]).await?;
    let waits = Page::After(bell.clone(), json!(added).to_string());
    rig.app.boards.set(LEVER_API, waits);
    let rig = rig.watched();
    let mut events = rig.app.ctx.events.subscribe();
    let scan = rig.app.call("scan.run", json!({})).await?;
    let all = json!({});
    let list = loop {
        let list = rig.app.call("jobs.list", all.clone()).await?;
        if list["to_score"]
            .as_array()
            .is_some_and(|ids| ids.len() == 3)
        {
            break list;
        }
        events.recv().await?;
    };
    rig.app.quiet().await?;
    assert_eq!(rig.operations().await?, 0, "the first scan still runs");
    let held = rig.holds_a_call();
    let press = json!({ "jobs": list["to_score"], "price": price(&list) });
    rig.app.call("scoring.run", press).await?;
    heard(held.reached).await?;
    bell.notify_one();
    ended(&mut events, &scan["id"]).await?;
    rig.app.quiet().await?;
    let run = rig.status().await?["run"].clone();
    assert_eq!((&run["total"], &run["left"]), (&json!(3), &Value::Null));
    held.go.send(()).map_err(|()| "the server let go of it")?;
    rig.has_asked(7).await?;
    let asked = rig.asked();
    assert!(
        asked[..3].iter().all(|title| title.starts_with("Named")),
        "{asked:?}"
    );
    Ok(())
}
