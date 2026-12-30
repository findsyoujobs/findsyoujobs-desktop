//! 1 press of "Score now" while a scan goes on: the app scores the jobs that the bar named, and no other.

use findsyoujobs_fake_llm::{FakeLlm, Received};

use super::model::{connect_to, streamed};
use super::price::price;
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
        let fake = FakeLlm::start().await?;
        let rig = Self {
            app,
            fake,
            bell,
            scan: Value::Null,
        };
        rig.wants(&json!([pune()])).await?;
        rig.app.follow(&[GREENHOUSE, LEVER]).await?;
        rig.fake.otherwise(|_| streamed(REPLY));
        connect_to(&rig.fake, &rig.app.ctx).await?;
        for kind in ["extract", "mail"] {
            let off = json!({ "kind": kind });
            rig.app.call("llm.routes.set", off).await?;
        }
        rig.app
            .call("settings.update", json!({ "scoring_cap": 1 }))
            .await?;
        rig.keeps_resume("# Asha").await?;
        rig.starts_scan().await
    }

    async fn starts_scan(mut self) -> Result<Self, Box<dyn Error>> {
        self.scan = self.app.call("scan.run", json!({})).await?["id"].clone();
        self.has_read_1_board().await?;
        Ok(self)
    }

    /// Starts another scan, which reads `first` and waits for `second`.
    async fn scans_again(
        mut self,
        first: &[Value],
        second: &[Value],
    ) -> Result<Self, Box<dyn Error>> {
        self.app.boards.list(GREENHOUSE_API, first);
        self.bell = Arc::new(Notify::new());
        let page = Page::After(self.bell.clone(), json!(second).to_string());
        self.app.boards.set(LEVER_API, page);
        self.starts_scan().await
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

    async fn wants(&self, places: &Value) -> Outcome {
        let input = json!({ "places": places });
        self.app.call("prefs.save", input).await?;
        Ok(())
    }

    async fn keeps_resume(&self, markdown: &str) -> Outcome {
        let resume =
            json!({ "markdown": markdown, "source_format": "typed", "source_filename": null });
        self.app.call("resume.save", resume).await?;
        Ok(())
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

    async fn names(&self, view: &Value) -> Result<Vec<Value>, Box<dyn Error>> {
        let list = self.app.call("jobs.list", view.clone()).await?;
        Ok(list["to_score"].as_array().ok_or("no ids")?.clone())
    }

    /// How many jobs the bar names in this view.
    async fn named(&self, view: &Value) -> Result<usize, Box<dyn Error>> {
        Ok(self.names(view).await?.len())
    }

    /// Presses "Score now" in this view, waits until each job that the bar named has its score, and returns
    /// their number.
    async fn press(&self, view: &Value) -> Result<usize, Box<dyn Error>> {
        let named = self.names(view).await?;
        let list = self.app.call("jobs.list", view.clone()).await?;
        let input = json!({ "jobs": named, "price": price(&list) });
        self.app.call("scoring.run", input).await?;
        self.status(|status| status["run"].is_null()).await?;
        Ok(named.len())
    }

    async fn scan_ends(&self) -> Outcome {
        self.bell.notify_one();
        let id = json!({ "id": self.scan });
        let ended = self
            .until("operations.get", id, |scan| !scan["finished_at"].is_null())
            .await?;
        assert_eq!(ended["state"], "succeeded");
        Ok(())
    }

    /// Lets the scan end, and every score after it, and returns how many calls the model has heard by then.
    async fn calls_after_the_scan(&self) -> Result<usize, Box<dyn Error>> {
        self.scan_ends().await?;
        self.status(|status| status["run"].is_null()).await?;
        Ok(self.asked().len())
    }

    fn asked(&self) -> Vec<String> {
        self.fake.requests().iter().map(title).collect()
    }
}

fn pune() -> Value {
    json!({ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" })
}

#[tokio::test]
async fn r6_26_a_press_during_a_scan_scores_no_job_that_the_scan_adds() -> Outcome {
    let mut first = jobs(1, "Recent", 10, RECENT);
    first.extend(jobs(100, "Older", 40, OLDER));
    let second = [
        on_lever("u", "Unclear", "Koregaon Heights", 1),
        on_lever("a", "Added 0", "Pune", 1),
        on_lever("b", "Added 1", "Pune", 2),
        on_lever("f", "Added older", "Pune", 40),
        on_lever("g", "Elsewhere", "Berlin, Germany", 1),
    ];
    let rig = Rig::scanning(&first, &second).await?;
    let all = json!({});
    assert_eq!(rig.press(&all).await?, 10);
    let calls = rig.calls_after_the_scan().await?;
    assert_eq!(calls, 10, "the bar named 10 jobs");
    assert_eq!(rig.press(&all).await?, 3, "the new ones need their press");
    let asked = rig.asked();
    assert_eq!(asked[10..], ["Added 0", "Added 1", "Unclear"]);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_press_during_a_scan_scores_no_older_job_of_the_closed_fold() -> Outcome {
    let mut first = jobs(1, "Recent", 3, RECENT);
    first.extend(jobs(100, "Older", 40, OLDER));
    let rig = Rig::scanning(&first, &[]).await?;
    let view = json!({ "min_score": 85, "shows_older": false });
    assert_eq!(rig.press(&view).await?, 3);
    let calls = rig.calls_after_the_scan().await?;
    assert_eq!(calls, 3, "the bar named 3 jobs");
    let named = rig.named(&view).await?;
    assert_eq!(named, 40, "a tab with only older jobs has no fold");
    Ok(())
}

#[tokio::test]
async fn r6_26_a_new_resume_during_a_scan_scores_no_job_again() -> Outcome {
    let mut first = jobs(1, "Recent", 10, RECENT);
    let all = json!({});
    let rig = Rig::scanning(&first, &[]).await?;
    rig.scan_ends().await?;
    assert_eq!(rig.press(&all).await?, 10);
    first.push(greenhouse_job(900, "New one", "Pune", RECENT));
    let rig = rig.scans_again(&first, &[]).await?;
    assert_eq!(rig.press(&all).await?, 1);
    let more = "I ran the ledger of a bank. ".repeat(20);
    rig.keeps_resume(&format!("# Asha\n\n{more}")).await?;
    let calls = rig.calls_after_the_scan().await?;
    assert_eq!(calls, 10 + 1, "the bar named 1 job");
    assert_eq!(rig.named(&all).await?, 11, "each needs its own press");
    Ok(())
}

#[tokio::test]
async fn r6_26_a_job_that_a_board_changes_during_a_scan_is_not_scored_again() -> Outcome {
    let mut first = jobs(1, "Recent", 1, RECENT);
    let mut old: Vec<_> = (0..12)
        .map(|at| on_lever(&format!("o{at}"), &format!("Scored {at}"), "Pune", 2))
        .collect();
    let all = json!({});
    let rig = Rig::scanning(&first, &old).await?;
    rig.scan_ends().await?;
    assert_eq!(rig.press(&all).await?, 13);
    first.push(greenhouse_job(900, "New one", "Pune", RECENT));
    for job in &mut old {
        job["description"] = json!(format!("{DUTIES} We changed 1 line."));
    }
    let rig = rig.scans_again(&first, &old).await?;
    assert_eq!(rig.press(&all).await?, 1);
    let calls = rig.calls_after_the_scan().await?;
    assert_eq!(calls, 13 + 1, "the bar named 1 job");
    assert_eq!(rig.named(&all).await?, 12);
    Ok(())
}

#[tokio::test]
async fn r6_26_the_jobs_of_a_place_that_comes_back_during_a_scan_are_not_scored() -> Outcome {
    let berlin = json!({ "geonames_id": 2_950_159, "label": "Berlin", "kind": "city" });
    let mut first = jobs(1, "Recent", 2, RECENT);
    first.extend((0..30).map(|at| {
        let title = format!("Berlin {at}");
        greenhouse_job(200 + at, &title, "Berlin, Germany", RECENT)
    }));
    let all = json!({});
    let rig = Rig::scanning(&[], &[]).await?;
    rig.scan_ends().await?;
    rig.wants(&json!([pune(), berlin])).await?;
    let rig = rig.scans_again(&first, &[]).await?;
    rig.scan_ends().await?;
    rig.wants(&json!([pune()])).await?;
    let rig = rig.scans_again(&first, &[]).await?;
    assert_eq!(rig.press(&all).await?, 2);
    rig.wants(&json!([pune(), berlin])).await?;
    let calls = rig.calls_after_the_scan().await?;
    assert_eq!(calls, 2, "the bar named 2 jobs");
    assert_eq!(rig.named(&all).await?, 30);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_job_that_the_user_takes_out_of_left_out_is_not_scored() -> Outcome {
    let mut first = jobs(1, "Recent", 2, RECENT);
    first.push(greenhouse_job(301, "Elsewhere", "Berlin, Germany", RECENT));
    let rig = Rig::scanning(&first, &[]).await?;
    assert_eq!(rig.press(&json!({})).await?, 2);
    let left = rig.app.jobs(json!({ "tab": "left_out" })).await?;
    let id = json!({ "id": left[0]["id"] });
    rig.app.call("jobs.restore", id).await?;
    let calls = rig.calls_after_the_scan().await?;
    assert_eq!(calls, 2, "the bar named 2 jobs");
    assert_eq!(rig.named(&json!({})).await?, 1);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_start_7_days_after_a_quit_during_a_scan_scores_nothing_by_itself() -> Outcome {
    let rig = Rig::scanning(&jobs(1, "Recent", 2, RECENT), &[]).await?;
    assert_eq!(rig.press(&json!({})).await?, 2);
    let mut later = jobs(1, "Recent", 2, RECENT);
    later.extend(jobs(500, "Later", 25, "2026-12-30T00:00:00Z"));
    rig.app.boards.list(GREENHOUSE_API, &later);
    let app = rig.app.restarted(NOW + 7 * DAY).await?;
    connect_to(&rig.fake, &app.ctx).await?;
    let newest = json!({ "kind": "scan", "limit": 1 });
    let again = app.call("operations.list", newest).await?;
    let scan = again["operations"][0]["id"].clone();
    assert_ne!(scan, rig.scan, "the scan that the quit cut runs again");
    let rig = Rig { app, scan, ..rig };
    rig.has_read_1_board().await?;
    rig.bell.notify_waiters();
    let calls = rig.calls_after_the_scan().await?;
    assert_eq!(calls, 2, "nobody pressed after the start");
    assert_eq!(rig.named(&json!({})).await?, 25);
    Ok(())
}
