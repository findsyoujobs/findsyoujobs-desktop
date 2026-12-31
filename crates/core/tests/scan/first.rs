//! The first scan: it starts when the user finishes onboarding, and it outlives a quit.

use super::*;

const PUBLISHED: &str = "2026-12-20T00:00:00Z";

impl App {
    /// Answers every step before the last one, the site for referrals.
    async fn at_the_last_step(&self) -> Outcome {
        for step in ["language", "model"] {
            self.complete(step).await?;
        }
        let resume = json!({ "markdown": "# Asha Raman", "source_format": "typed" });
        self.call("resume.save", resume).await?;
        self.complete("resume").await?;
        self.call("prefs.save", json!({ "titles": ["Engineer"] }))
            .await?;
        for step in ["wanted", "chrome", "mailbox"] {
            self.complete(step).await?;
        }
        Ok(())
    }

    async fn complete(&self, step: &str) -> Result<Value, CoreError> {
        self.call("onboarding.complete", json!({ "step": step }))
            .await
    }

    /// Every scan, the newest first.
    async fn scans(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let list = self
            .call("operations.list", json!({ "kind": "scan" }))
            .await?;
        Ok(list["operations"].as_array().ok_or("no scans")?.clone())
    }

    /// The states of every scan, the newest first, once none is queued or runs.
    pub async fn settled(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let mut events = self.ctx.events.subscribe();
        let wait = async {
            loop {
                let scans = self.scans().await?;
                let states: Vec<Value> = scans.iter().map(|scan| scan["state"].clone()).collect();
                if !states.contains(&json!("queued")) && !states.contains(&json!("running")) {
                    return Ok(states);
                }
                events.recv().await?;
            }
        };
        let limit = Deadline::lasting(Duration::from_secs(30));
        Clock::start(0).within(limit, wait).await?
    }

    /// Waits until the running scan reports `note`.
    pub(crate) async fn heard(
        &self,
        events: &mut broadcast::Receiver<Event>,
        note: &str,
    ) -> Outcome {
        let wait = async {
            while serde_json::to_value(events.recv().await?)?["progress_note"] != note {}
            Ok(())
        };
        let limit = Deadline::lasting(Duration::from_secs(30));
        Clock::start(0).within(limit, wait).await?
    }
}

fn engineers() -> Boards {
    let boards = Boards::default();
    let jobs = [
        greenhouse_job(1, "Engineer", "Pune", PUBLISHED),
        greenhouse_job(2, "Nurse", "Pune", PUBLISHED),
    ];
    boards.list(GREENHOUSE_API, &jobs);
    boards
}

#[tokio::test]
async fn the_last_step_of_onboarding_starts_1_scan_for_what_the_user_wants() -> Outcome {
    let app = App::open(engineers()).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.at_the_last_step().await?;
    assert_eq!(app.scans().await?.len(), 0);

    let done = json!({ "step": "done", "site": "Peoplesite" });
    let (once, twice) = tokio::join!(app.complete("people"), app.complete("people"));
    assert_eq!((once?, twice?), (done.clone(), done));
    assert_eq!(app.settled().await?, ["succeeded"], "2 presses, 1 scan");
    assert_eq!(app.scans().await?[0]["requested_by"], "user");
    assert_eq!(app.titles(json!({})).await?, ["Engineer"]);

    app.complete("people").await?;
    app.complete("language").await?;
    assert_eq!(app.scans().await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_search_with_no_title_is_refused_and_starts_no_scan() -> Outcome {
    let app = App::open(engineers()).await?;
    for step in ["language", "model"] {
        app.complete(step).await?;
    }
    let resume = json!({ "markdown": "# Asha Raman", "source_format": "typed" });
    app.call("resume.save", resume).await?;
    app.complete("resume").await?;
    let refused = app.complete("wanted").await.map_err(|error| error.code());
    assert_eq!(refused, Err(ErrorCode::NoTitle));
    assert_eq!(app.scans().await?.len(), 0);
    Ok(())
}

#[tokio::test]
async fn a_first_scan_that_a_quit_cut_short_goes_on_by_itself_at_the_next_start() -> Outcome {
    let boards = engineers();
    boards.set(LEVER_API, Page::Never);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, LEVER]).await?;
    app.at_the_last_step().await?;
    let mut events = app.ctx.events.subscribe();
    app.complete("people").await?;
    app.heard(&mut events, "1/2/1").await?;
    assert_eq!(app.titles(json!({})).await?, ["Engineer"]);

    app.boards.list(
        LEVER_API,
        &[lever_job("a", "Data Engineer", "Pune", NOW - DAY)],
    );
    let app = app.restarted(NOW + 60_000).await?;
    let step = app.call("onboarding.state", json!({})).await?;
    assert_eq!(step["step"], "done");
    assert_eq!(app.settled().await?, ["succeeded", "interrupted"]);
    let scans = app.scans().await?;
    assert_eq!(scans[0]["requested_by"], "app");
    assert_eq!(scans[1]["retried_as"], scans[0]["id"]);
    assert_eq!(
        app.titles(json!({})).await?,
        ["Data Engineer", "Engineer"],
        "the job the first scan kept is there 1 time"
    );
    Ok(())
}

/// The count in the progress is the count of the list, while another board has only some of its jobs in.
#[tokio::test]
async fn the_live_count_holds_the_jobs_of_a_board_that_is_still_read() -> Outcome {
    let boards = Boards::default();
    let bell = Arc::new(Notify::new());
    let engineer = json!({ "jobs": [greenhouse_job(1, "Engineer", "Pune", PUBLISHED)] });
    boards.set(
        GREENHOUSE_API,
        Page::After(bell.clone(), engineer.to_string()),
    );
    let open = |id: &str| json!({ "id": id, "jobOpeningName": "Designer" });
    let list = json!({ "result": [open("1"), open("2")] });
    let whole = json!({ "result": { "jobOpening": { "description": DUTIES } } });
    boards.set(
        "acme.bamboohr.com/careers/list",
        Page::Text(list.to_string()),
    );
    boards.set(
        "acme.bamboohr.com/careers/1/detail",
        Page::Text(whole.to_string()),
    );
    boards.set("acme.bamboohr.com/careers/2/detail", Page::Never);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, "https://acme.bamboohr.com/careers"])
        .await?;
    let mut events = app.ctx.events.subscribe();
    app.call("scan.run", json!({})).await?;
    let half = async {
        while app.titles(json!({})).await?.is_empty() {
            tokio::task::yield_now().await;
        }
        Ok::<_, Box<dyn Error>>(())
    };
    let limit = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(limit, half).await??;
    bell.notify_one();
    app.heard(&mut events, "1/2/2").await?;
    assert_eq!(app.titles(json!({})).await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_scan_that_2_quits_cut_short_waits_for_the_user() -> Outcome {
    let boards = engineers();
    boards.set(LEVER_API, Page::Never);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, LEVER]).await?;
    let mut events = app.ctx.events.subscribe();
    app.call("scan.run", json!({})).await?;
    app.heard(&mut events, "1/2/2").await?;

    let app = app.restarted(NOW + 60_000).await?;
    let started = async {
        while app.scans().await?[0]["state"] != "running" {
            tokio::task::yield_now().await;
        }
        Ok::<_, Box<dyn Error>>(())
    };
    let limit = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(limit, started).await??;

    let app = app.restarted(NOW + 120_000).await?;
    assert_eq!(app.settled().await?, ["interrupted", "interrupted"]);
    scan::recover(&app.ctx).await?;
    assert_eq!(app.scans().await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_start_after_a_scan_that_ended_queues_no_scan() -> Outcome {
    let app = App::open(engineers()).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let app = app.restarted(NOW + 60_000).await?;
    assert_eq!(app.settled().await?, ["succeeded"]);
    Ok(())
}
