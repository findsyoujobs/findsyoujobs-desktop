//! The boards that list the newest jobs of many companies. The app ships with them, and a job that leaves such a list
//! can still be open.

use super::*;
use crate::left_out::{berlin, pune};

const REMOTIVE: &str = "https://remotive.com";
const REMOTIVE_API: &str = "remotive.com/api/remote-jobs";
const JOBICY: &str = "https://jobicy.com/?feed=job_feed";
const JOBICY_FEED: &str = "jobicy.com/?feed=job_feed";

fn job(number: u32, title: &str, company: &str, place: &str) -> Value {
    json!({
        "url": format!("https://remotive.com/remote-jobs/software/{number}"),
        "title": title,
        "company_name": company,
        "candidate_required_location": place,
        "publication_date": "2026-12-20T00:00:00",
        "description": DUTIES,
    })
}

fn list(jobs: &[Value]) -> Page {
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
