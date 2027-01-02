//! The boards that list the newest jobs of many companies. The app ships with them, and a job that leaves such a list
//! can still be open.

use super::*;
use crate::left_out::{berlin, pune};

pub const REMOTIVE: &str = "https://remotive.com";
pub const REMOTIVE_API: &str = "remotive.com/api/remote-jobs";
const JOBICY: &str = "https://jobicy.com/?feed=job_feed";
const JOBICY_FEED: &str = "jobicy.com/?feed=job_feed";

pub fn job(number: u32, title: &str, company: &str, place: &str) -> Value {
    json!({
        "url": format!("https://remotive.com/remote-jobs/software/{number}"),
        "title": title,
        "company_name": company,
        "candidate_required_location": place,
        "publication_date": "2026-12-20T00:00:00",
        "description": DUTIES,
    })
}

pub fn list(jobs: &[Value]) -> Page {
    Page::Text(json!({ "jobs": jobs }).to_string())
}

#[tokio::test]
async fn a_job_that_leaves_a_list_of_the_newest_jobs_stays_open() -> Outcome {
    let boards = Boards::default();
    let [old, new] = [
        job(1, "Pilot", "Initech", "India"),
        job(2, "Baker", "Hooli", "Worldwide"),
    ];
    boards.set(REMOTIVE_API, list(&[old]));
    let app = App::with_registry(boards.clone(), &[REMOTIVE]).await?;
    app.scan().await?;
    boards.set(REMOTIVE_API, list(&[new]));
    app.seam.move_wall(DAY);
    app.scan().await?;
    let mut jobs = app.jobs(json!({})).await?;
    jobs.sort_by_key(|job| job["company"].to_string());
    let named: Vec<_> = jobs
        .iter()
        .map(|job| (&job["company"], &job["title"], &job["location"]))
        .collect();
    assert_eq!(
        named,
        [
            (&json!("Hooli"), &json!("Baker"), &json!("Anywhere")),
            (&json!("Initech"), &json!("Pilot"), &json!("India")),
        ]
    );
    let closed = app.jobs(json!({ "tab": "closed" })).await?;
    assert_eq!(closed, Vec::<Value>::new());
    Ok(())
}

#[tokio::test]
async fn a_left_out_job_of_a_list_of_the_newest_jobs_keeps_its_text() -> Outcome {
    let boards = Boards::default();
    boards.set(REMOTIVE_API, list(&[job(1, "Pilot", "Initech", "Germany")]));
    let app = App::with_registry(boards.clone(), &[REMOTIVE]).await?;
    app.call("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    app.call("prefs.save", pune()).await?;
    app.scan().await?;
    boards.set(REMOTIVE_API, list(&[]));
    app.seam.move_wall(DAY);
    app.scan().await?;
    let asked = app.server.paths().len();
    let left_out = app.first_in("left_out").await?;
    assert_eq!(left_out["misses"], "place");
    let id = json!({ "id": left_out["id"] });
    let opened = app.call("jobs.read", id).await?;
    let text = opened["description"].as_str().unwrap_or_default();
    assert!(text.contains("billing service"), "{text}");
    assert_eq!(app.server.paths().len(), asked, "the app has the text");
    app.call("prefs.save", berlin()).await?;
    assert_eq!(app.first_in("all").await?["title"], "Pilot");
    Ok(())
}

#[tokio::test]
async fn a_followed_board_of_many_companies_has_the_name_of_none_of_them() -> Outcome {
    let boards = Boards::default();
    boards.set(REMOTIVE_API, list(&[job(1, "Pilot", "Initech", "India")]));
    let app = App::with_registry(boards, &[REMOTIVE]).await?;
    let answer = app
        .call(
            "sources.follow",
            json!({ "company": "remotive.com/remote-jobs" }),
        )
        .await?;
    assert_eq!(answer["url"], REMOTIVE);
    app.scan().await?;
    let followed = app.followed().await?;
    assert_eq!(followed.len(), 1);
    assert_eq!(followed[0]["company"], Value::Null);
    assert_eq!(followed[0]["last_read"]["jobs"], 1);
    Ok(())
}

#[tokio::test]
async fn a_feed_that_the_user_follows_by_its_address_brings_its_jobs_into_the_list() -> Outcome {
    let boards = Boards::default();
    boards.set(JOBICY_FEED, Page::Text(fixture("jobicy.xml")?));
    let app = App::open(boards).await?;
    let answer = app
        .call("sources.follow", json!({ "company": JOBICY }))
        .await?;
    assert_eq!(
        (&answer["url"], &answer["source"]),
        (&json!(JOBICY), &json!("rss"))
    );
    app.scan().await?;
    let mut jobs = app.jobs(json!({})).await?;
    jobs.sort_by_key(|job| job["company"].to_string());
    let named: Vec<_> = jobs
        .iter()
        .map(|job| [&job["company"], &job["title"], &job["source"]])
        .collect();
    assert_eq!(
        json!(named),
        json!([
            [
                "TripActions",
                "Premier Corporate Travel Consultant, Fashion & Executive Travel",
                "rss"
            ],
            [
                "Welo Global",
                "Sterrennacht Catalan \u{2013} Audio Transcription Adjudicator",
                "rss"
            ],
        ])
    );
    let job = app.call("jobs.get", json!({ "id": jobs[1]["id"] })).await?;
    let text = job["description"].as_str().unwrap_or_default();
    assert!(text.contains("Produce accurate, human-generated"), "{text}");
    let followed = app.followed().await?;
    assert_eq!(followed.len(), 1);
    let read = &followed[0]["last_read"];
    assert_eq!((&read["jobs"], &read["failure"]), (&json!(2), &Value::Null));
    Ok(())
}

pub fn remotive(is_enabled: bool, in_list: u32, last_read: &Value) -> Value {
    json!({ "source": "remotive", "countries": [], "is_enabled": is_enabled, "in_list": in_list, "last_read": last_read })
}

#[tokio::test]
async fn r5_40_the_user_turns_an_open_board_off_and_its_jobs_stay_open() -> Outcome {
    let boards = Boards::default();
    boards.set(REMOTIVE_API, list(&[job(1, "Pilot", "Initech", "India")]));
    let app = App::with_registry(boards, &[REMOTIVE]).await?;
    assert_eq!(app.job_boards().await?, [remotive(true, 0, &Value::Null)]);
    app.scan().await?;
    let read = json!({ "at": NOW, "jobs": 1, "not_wanted": 0, "unread": 0, "failure": null });
    assert_eq!(app.job_boards().await?, [remotive(true, 1, &read)]);

    app.turn("remotive", false).await?;
    assert_eq!(app.job_boards().await?, [remotive(false, 1, &read)]);
    app.seam.move_wall(DAY);
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.server.paths().len(), 1, "the board was not asked again");
    assert_eq!(app.job_boards().await?, [remotive(false, 1, &Value::Null)]);
    assert_eq!(app.titles(json!({})).await?, ["Pilot"]);
    let closed = app.jobs(json!({ "tab": "closed" })).await?;
    assert_eq!(closed, Vec::<Value>::new());

    app.turn("remotive", true).await?;
    app.scan().await?;
    assert_eq!(app.server.paths().len(), 2);
    assert_eq!(app.job_boards().await?[0]["last_read"]["jobs"], 1);
    Ok(())
}

/// Remotive lists 6 jobs. 1 is left out, 1 goes to the trash, 1 closes, and 1 has an application for a while. A job
/// of Acme's own board is none of them.
#[tokio::test]
async fn r5_40_a_job_board_counts_only_its_jobs_that_are_in_the_list() -> Outcome {
    let boards = Boards::default();
    let of = |number, title, company| job(number, title, company, "India");
    let jobs = [
        of(1, "Pilot", "Initech"),
        of(2, "Pilot", "Hooli"),
        of(3, "Pilot", "Trashed"),
        of(4, "Pilot", "Closed"),
        of(5, "Pilot", "Applied"),
        of(6, "Pilot", "Left out"),
    ];
    boards.set(REMOTIVE_API, list(&jobs));
    let pilot = greenhouse_job(7, "Pilot", "Pune", "2026-12-20T00:00:00Z");
    boards.list(GREENHOUSE_API, &[pilot]);
    let app = App::with_registry(boards, &[REMOTIVE]).await?;
    let search = json!({ "titles": ["Pilot"], "exclude_companies": ["Left out"] });
    app.call("prefs.save", search).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let in_list = async || {
        let boards = app.job_boards().await?;
        Ok::<_, Box<dyn Error>>(boards[0]["in_list"].clone())
    };
    assert_eq!(in_list().await?, 5);
    let left_out = app.jobs(json!({ "tab": "left_out" })).await?;
    assert_eq!(left_out[0]["company"], "Left out");
    let jobs = app.jobs(json!({})).await?;
    assert_eq!(jobs.len(), 6);
    let id = |company: &str| {
        let job = jobs.iter().find(|job| job["company"] == company);
        job.and_then(|job| job["id"].as_str().map(str::to_owned))
    };
    app.call("jobs.trash", json!({ "id": id("Trashed") }))
        .await?;
    assert_eq!(in_list().await?, 4);
    let closed = id("Closed");
    let close = "UPDATE jobs SET closed_at = 1 WHERE id = ?1";
    let close = move |db: &Connection| Ok(db.execute(close, [closed])?);
    app.ctx.store.write(close).await?;
    assert_eq!(in_list().await?, 3);
    let sent = json!({
        "title": "Pilot", "company": "Applied", "stage": "applied", "applied_at": NOW,
        "url": "https://remotive.com/remote-jobs/software/5",
    });
    app.call("applications.add_manual", sent).await?;
    assert_eq!(in_list().await?, 2);
    let remove = |db: &Connection| Ok(db.execute("UPDATE applications SET removed_at = 1", [])?);
    app.ctx.store.write(remove).await?;
    assert_eq!(in_list().await?, 3);
    app.turn("remotive", false).await?;
    app.scan().await?;
    assert_eq!(in_list().await?, 3, "they stay while the board is off");
    Ok(())
}

#[tokio::test]
async fn r5_40_a_board_stays_off_after_a_restart() -> Outcome {
    let app = App::with_registry(Boards::default(), &[REMOTIVE]).await?;
    app.turn("remotive", false).await?;
    let app = app.restarted(NOW + DAY).await?;
    assert_eq!(app.job_boards().await?, [remotive(false, 0, &Value::Null)]);
    app.scan().await?;
    assert_eq!(app.server.paths(), Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn r5_40_a_scan_that_runs_keeps_a_board_that_the_user_turns_off() -> Outcome {
    let (boards, bell) = (Boards::default(), Arc::new(Notify::new()));
    let jobs = json!({ "jobs": [job(1, "Pilot", "Initech", "India")] });
    boards.set(REMOTIVE_API, Page::After(bell.clone(), jobs.to_string()));
    let app = App::with_registry(boards, &[REMOTIVE]).await?;
    let mut seen = app.server.seen.subscribe();
    let (events, turned) = tokio::join!(app.scan(), async {
        seen.wait_for(|seen| !seen.is_empty()).await?;
        app.turn("remotive", false).await?;
        bell.notify_one();
        Ok::<_, Box<dyn Error>>(())
    });
    turned?;
    assert_eq!(last(&events?, "state"), "succeeded");
    assert_eq!(app.titles(json!({})).await?, ["Pilot"]);
    app.scan().await?;
    assert_eq!(app.server.paths().len(), 1);
    Ok(())
}

#[tokio::test]
async fn r5_40_a_scan_with_each_job_board_off_reads_the_companies_and_then_nothing() -> Outcome {
    let boards = Boards::default();
    boards.set(REMOTIVE_API, list(&[job(1, "Pilot", "Initech", "India")]));
    let baker = greenhouse_job(2, "Baker", "Pune", "2026-12-20T00:00:00Z");
    boards.list(GREENHOUSE_API, &[baker]);
    let app = App::with_registry(boards, &[REMOTIVE]).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.turn("remotive", false).await?;
    app.scan().await?;
    assert_eq!(app.titles(json!({})).await?, ["Baker"]);
    let asked = app.server.paths().len();

    app.call("sources.unfollow", json!({ "url": GREENHOUSE }))
        .await?;
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.server.paths().len(), asked);
    let last_scan = &app.call("sources.list", json!({})).await?["last_scan"];
    let said = ["read", "unread", "read_none"].map(|field| last_scan[field].clone());
    assert_eq!(said, [json!(0), json!([]), json!(false)]);
    assert_eq!(app.titles(json!({})).await?, ["Baker"]);
    Ok(())
}

#[tokio::test]
async fn r5_40_an_open_board_that_the_user_follows_turns_on() -> Outcome {
    let boards = Boards::default();
    boards.set(REMOTIVE_API, list(&[job(1, "Pilot", "Initech", "India")]));
    let app = App::with_registry(boards, &[REMOTIVE]).await?;
    app.turn("remotive", false).await?;
    app.follow(&[REMOTIVE]).await?;
    assert_eq!(app.job_boards().await?, [remotive(true, 0, &Value::Null)]);
    app.scan().await?;
    assert_eq!(app.titles(json!({})).await?, ["Pilot"]);
    Ok(())
}

/// A feed that the user follows is neither a job board nor a kind of company board.
#[tokio::test]
async fn r5_40_the_app_counts_the_kinds_of_company_board_that_a_scan_reads() -> Outcome {
    let app = App::with_registry(Boards::default(), &[REMOTIVE]).await?;
    let counted = async || {
        let list = app.call("sources.list", json!({})).await?;
        let boards = list["job_boards"].as_array().map(Vec::len);
        Ok::<_, CoreError>((list["company_systems"].clone(), boards))
    };
    assert_eq!(counted().await?, (json!(0), Some(1)));
    app.follow(&[
        JOBICY,
        GREENHOUSE,
        "https://boards.greenhouse.io/globex",
        LEVER,
    ])
    .await?;
    assert_eq!(counted().await?, (json!(2), Some(1)));
    Ok(())
}

#[tokio::test]
async fn r5_40_the_open_boards_that_ship_are_on_and_can_be_turned_off() -> Outcome {
    let server = Boards::default().serve().await?;
    let app = App::on(TempDir::new()?, Boards::default(), server, NOW).await?;
    let open = [
        "remoteok",
        "remotive",
        "arbeitnow",
        "hackernews",
        "weworkremotely",
    ];
    let shown = |on: bool| open.map(|source| json!([source, on])).to_vec();
    let listed = async || {
        let boards = app.job_boards().await?;
        let boards = boards.iter();
        let row = |board: &Value| json!([board["source"], board["is_enabled"]]);
        Ok::<_, Box<dyn Error>>(boards.map(row).collect::<Vec<_>>())
    };
    assert_eq!(listed().await?, shown(true));
    let list = app.call("sources.list", json!({})).await?;
    assert_eq!(list["company_systems"], 11);
    for source in open {
        app.turn(source, false).await?;
    }
    assert_eq!(listed().await?, shown(false));
    Ok(())
}
