//! What `scan.steps` says of the newest scan, for the candidate who watches it.

use super::*;

impl App {
    /// The steps of the newest scan.
    pub async fn steps(&self) -> Result<Value, Box<dyn Error>> {
        Ok(self.call("scan.steps", json!({})).await?["scan"].take())
    }

    /// The steps of the scan once they are as `is_there` wants them.
    pub async fn steps_at(
        &self,
        events: &mut broadcast::Receiver<Event>,
        is_there: impl Fn(&Value) -> bool,
    ) -> Result<Value, Box<dyn Error>> {
        let reached = async {
            loop {
                let steps = self.steps().await?;
                if is_there(&steps) {
                    return Ok(steps);
                }
                while !matches!(events.recv().await?, Event::ScanChanged) {}
            }
        };
        Clock::start(0).within(HANGS, reached).await?
    }
}

fn two_jobs() -> [Value; 2] {
    let published = "2026-12-20T00:00:00Z";
    ["Engineer", "Product Designer"]
        .map(|title| greenhouse_job(title.len() as u32, title, "Pune", published))
}

#[tokio::test]
async fn the_company_boards_are_1_step_with_what_each_kind_gave() -> Outcome {
    let (boards, bell) = (Boards::default(), Arc::new(Notify::new()));
    boards.list(GREENHOUSE_API, &two_jobs());
    let lever = json!([lever_job("a", "Engineer", "Pune", NOW)]).to_string();
    boards.set(LEVER_API, Page::After(Arc::clone(&bell), lever));
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, LEVER]).await?;
    assert_eq!(app.steps().await?, Value::Null, "no scan ran yet");

    let mut events = app.ctx.events.subscribe();
    let mut ends = app.ctx.events.subscribe();
    let asked = app.call("scan.run", json!({})).await?;
    let half = app.steps_at(&mut events, |steps| steps["companies"]["over"] == 1);
    let half = half.await?;
    assert_eq!(half["end"], Value::Null);
    let of_greenhouse = json!({ "source": "greenhouse", "new_jobs": 2 });
    let read = json!({ "total": 2, "over": 1, "failed": 0, "at": NOW, "kinds": [of_greenhouse] });
    assert_eq!(half["companies"], read);

    bell.notify_one();
    ended(&mut ends, &asked["id"]).await?;
    let whole = app.steps().await?;
    let of_lever = json!({ "source": "lever", "new_jobs": 1 });
    let kinds = json!([of_greenhouse, of_lever]);
    let read = json!({ "total": 2, "over": 2, "failed": 0, "at": NOW, "kinds": kinds });
    assert_eq!(
        whole,
        json!({ "end": { "at": NOW, "error": null }, "companies": read, "boards": [] })
    );

    app.boards.set(LEVER_API, Page::Status(404));
    app.scan().await?;
    let second = app.steps().await?;
    let read = json!({ "total": 2, "over": 2, "failed": 1, "at": NOW, "kinds": [] });
    assert_eq!(
        second["companies"], read,
        "a later scan starts from nothing"
    );
    Ok(())
}

#[tokio::test]
async fn a_board_that_rests_is_not_over() -> Outcome {
    let boards = Boards::default();
    let list = json!({ "jobs": two_jobs() }).to_string();
    let turns = vec![Page::SlowDown(Some("60")), Page::Text(list)];
    boards.set(GREENHOUSE_API, Page::InTurn(turns));
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    let mut waits = app.seam.waits();
    let mut ends = app.ctx.events.subscribe();
    let asked = app.call("scan.run", json!({})).await?;
    let rests = waits.wait_for(|waits| waits.iter().any(|wait| *wait >= Duration::from_secs(50)));
    Clock::start(0).within(HANGS, rests).await??;
    let steps = app.steps().await?;
    assert_eq!(steps["companies"]["over"], 0);
    assert_eq!(steps["end"], Value::Null);
    app.seam.run(A_MINUTE);
    ended(&mut ends, &asked["id"]).await?;
    assert_eq!(app.steps().await?["companies"]["failed"], 0);
    Ok(())
}

#[tokio::test]
async fn a_scan_that_ends_early_says_why() -> Outcome {
    let boards = Boards::default();
    boards.set(GREENHOUSE_API, Page::Never);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    let mut events = app.ctx.events.subscribe();
    let mut ends = app.ctx.events.subscribe();
    let asked = app.call("scan.run", json!({})).await?;
    app.steps_at(&mut events, |steps| steps["companies"]["total"] == 1)
        .await?;
    app.call("operations.cancel", json!({ "id": asked["id"] }))
        .await?;
    ended(&mut ends, &asked["id"]).await?;
    let steps = app.steps().await?;
    assert_eq!(steps["end"], json!({ "at": NOW, "error": "cancelled" }));
    assert_eq!(steps["companies"]["over"], 0);

    app.boards.set(GREENHOUSE_API, Page::Cut);
    let events = app.scan_as_time_passes().await?;
    assert_eq!(last(&events, "error_code"), "network");
    assert_eq!(app.steps().await?["end"]["error"], "network");
    Ok(())
}
