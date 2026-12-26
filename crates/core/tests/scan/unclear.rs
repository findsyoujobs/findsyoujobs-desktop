//! A job whose place the app can't be sure of stays in the list with a mark, after the sure ones.

use super::left_out::{BAMBOO, BAMBOO_API, BAMBOO_PAGE, bamboo_list, bamboo_page};
use super::*;

/// 5 pilots on 1 board, and an app that wants a pilot in Pune after 1 scan. The newest 2 have an unclear place.
async fn of_5_pilots() -> Result<App, Box<dyn Error>> {
    let boards = Boards::default();
    let jobs = [
        (1, "Koregaon Heights", "2026-12-23T00:00:00Z"),
        (2, "India", "2026-12-22T00:00:00Z"),
        (3, "Pune, India", "2026-12-21T00:00:00Z"),
        (4, "Pune", "2026-12-20T00:00:00Z"),
        (5, "Berlin", "2026-12-23T00:00:00Z"),
    ];
    let jobs = jobs.map(|(number, place, at)| greenhouse_job(number, "Pilot", place, at));
    boards.list(GREENHOUSE_API, &jobs);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    let pune = json!([{ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" }]);
    app.call("prefs.save", json!({ "titles": ["Pilot"], "places": pune }))
        .await?;
    app.scan().await?;
    Ok(app)
}

impl App {
    /// The places of the list, each with "sure", "unread" or "unclear".
    async fn states(&self, query: Value) -> Result<Vec<(String, &'static str)>, Box<dyn Error>> {
        let jobs = self.jobs(query).await?;
        let state = |job: &Value| {
            let is_unread = job["is_place_unread"].as_bool()?;
            let state = match (job["is_place_unclear"].as_bool()?, is_unread) {
                (true, true) => "both",
                (true, false) => "unclear",
                (false, true) => "unread",
                (false, false) => "sure",
            };
            Some((job["location"].as_str()?.to_owned(), state))
        };
        Ok(jobs.iter().filter_map(state).collect())
    }

    async fn sql(&self, sql: &'static str) -> Outcome {
        let run = self.ctx.store.write(move |db| Ok(db.execute_batch(sql)?));
        Ok(run.await?)
    }
}

fn are(rows: &[(&str, &'static str)]) -> Vec<(String, &'static str)> {
    let row = |(place, state): &(&str, &'static str)| ((*place).to_owned(), *state);
    rows.iter().map(row).collect()
}

#[tokio::test]
async fn r5_37_a_job_with_an_unclear_place_comes_after_the_sure_ones_in_every_order() -> Outcome {
    let app = of_5_pilots().await?;
    let newest = [
        ("Pune, India", "sure"),
        ("Pune", "sure"),
        ("Koregaon Heights", "unclear"),
        ("India", "unclear"),
    ];
    let oldest = [
        ("Pune", "sure"),
        ("Pune, India", "sure"),
        ("India", "unclear"),
        ("Koregaon Heights", "unclear"),
    ];
    for sort in ["best_match", "newest"] {
        assert_eq!(
            app.states(json!({ "sort": sort })).await?,
            are(&newest),
            "{sort}"
        );
    }
    let reversed = json!({ "sort": "newest", "reversed": true });
    assert_eq!(app.states(reversed).await?, are(&oldest));
    assert_eq!(
        app.states(json!({ "tab": "left_out" })).await?,
        are(&[("Berlin", "sure")])
    );
    Ok(())
}

#[tokio::test]
async fn r5_35_the_filter_hides_the_unclear_jobs_and_the_counts_say_how_many_there_are() -> Outcome
{
    let app = of_5_pilots().await?;
    let list = app.call("jobs.list", json!({})).await?;
    let numbers = |list: &Value| {
        let names = ["unclear", "hidden", "unfiltered"].map(|name| list[name].clone());
        (list["counts"]["all"].clone(), names)
    };
    assert_eq!(numbers(&list), (json!(4), [json!(2), json!(0), json!(4)]));

    let sure = json!({ "hide_unclear_places": true });
    let list = app.call("jobs.list", sure.clone()).await?;
    assert_eq!(numbers(&list), (json!(2), [json!(0), json!(2), json!(4)]));
    assert_eq!(
        app.states(sure).await?,
        are(&[("Pune, India", "sure"), ("Pune", "sure")])
    );

    let list = app.call("jobs.list", json!({ "tab": "left_out" })).await?;
    assert_eq!(list["unclear"], 0, "each tab counts its own");
    let found = app
        .call("jobs.list", json!({ "search": "koregaon" }))
        .await?;
    assert_eq!(found["unclear"], 1, "the count follows the search");
    Ok(())
}

#[tokio::test]
async fn r5_37_a_changed_search_marks_the_stored_jobs_again() -> Outcome {
    let app = of_5_pilots().await?;
    let india = json!([{ "geonames_id": 1_269_750, "label": "India", "kind": "country" }]);
    app.call("prefs.save", json!({ "places": india })).await?;
    let states = app.states(json!({})).await?;
    assert_eq!(
        states,
        are(&[
            ("India", "sure"),
            ("Pune, India", "sure"),
            ("Pune", "sure"),
            ("Koregaon Heights", "unclear")
        ])
    );
    app.call("prefs.save", json!({ "places": [] })).await?;
    let states = app.states(json!({})).await?;
    assert!(
        states.iter().all(|(_, state)| *state == "sure"),
        "{states:?}"
    );
    assert_eq!(states.len(), 5);
    Ok(())
}

#[tokio::test]
async fn r5_37_a_job_that_the_user_brings_back_has_no_mark() -> Outcome {
    let app = of_5_pilots().await?;
    let left_out = app.jobs(json!({ "tab": "left_out" })).await?;
    app.call("jobs.restore", json!({ "id": left_out[0]["id"] }))
        .await?;
    app.call("prefs.save", json!({ "titles": ["Pilot", "Baker"] }))
        .await?;
    let berlin = ("Berlin".to_owned(), "sure");
    assert!(app.states(json!({})).await?.contains(&berlin));
    Ok(())
}

#[tokio::test]
async fn r5_37_an_unclear_job_has_its_mark_while_the_scan_still_reads_another_board() -> Outcome {
    let boards = Boards::default();
    let job = greenhouse_job(1, "Pilot", "India", "2026-12-22T00:00:00Z");
    boards.list(GREENHOUSE_API, &[job]);
    boards.set(LEVER_API, Page::Never);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, LEVER]).await?;
    let pune = json!([{ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" }]);
    app.call("prefs.save", json!({ "titles": ["Pilot"], "places": pune }))
        .await?;
    let mut events = app.ctx.events.subscribe();
    app.call("scan.run", json!({})).await?;
    app.heard(&mut events, "1/2/1").await?;
    assert_eq!(app.states(json!({})).await?, are(&[("India", "unclear")]));
    Ok(())
}

#[tokio::test]
async fn r5_37_a_place_that_the_app_has_not_read_yet_is_not_unclear_and_no_filter_hides_it()
-> Outcome {
    let boards = Boards::default();
    let jobs = [(1, "Koregaon Heights"), (2, ""), (3, "Pune")]
        .map(|(number, place)| greenhouse_job(number, "Pilot", place, "2026-12-20T00:00:00Z"));
    boards.list(GREENHOUSE_API, &jobs);
    boards.set(BAMBOO_API, bamboo_list(""));
    boards.set(BAMBOO_PAGE, Page::Status(500));
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, BAMBOO]).await?;
    let pune = json!([{ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" }]);
    app.call("prefs.save", json!({ "titles": ["Pilot"], "places": pune }))
        .await?;
    app.scan().await?;
    let mut states = app.states(json!({})).await?;
    assert_eq!(states[..2], are(&[("Pune", "sure"), ("", "unread")]));
    states[2..].sort();
    assert_eq!(
        states[2..],
        are(&[("", "unclear"), ("Koregaon Heights", "unclear")])
    );
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(list["unclear"], 2);
    for row in list["jobs"].as_array().into_iter().flatten() {
        let job = app.call("jobs.get", json!({ "id": row["id"] })).await?;
        for state in ["is_place_unclear", "is_place_unread"] {
            assert_eq!(job[state], row[state], "{state} of {row}");
        }
    }
    let sure = json!({ "hide_unclear_places": true });
    let shown = are(&[("Pune", "sure"), ("", "unread")]);
    assert_eq!(app.states(sure).await?, shown);

    app.boards.set(BAMBOO_PAGE, bamboo_page("Baner Heights"));
    app.seam.move_wall(DAY);
    app.scan().await?;
    let states = app.states(json!({})).await?;
    assert!(states.contains(&("Baner Heights".to_owned(), "unclear")));
    assert_eq!(app.call("jobs.list", json!({})).await?["unclear"], 3);

    app.call("prefs.save", json!({ "places": [] })).await?;
    app.sql("UPDATE jobs SET location_text = '', description = '', posted_at = posted_at + 1 WHERE location_text = 'Pune'")
        .await?;
    let first = app.states(json!({ "sort": "newest" })).await?.remove(0);
    assert_eq!(
        first,
        (String::new(), "unread"),
        "with no wanted place it has no place in the order"
    );
    Ok(())
}
