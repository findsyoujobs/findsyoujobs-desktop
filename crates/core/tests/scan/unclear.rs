//! A job whose place the app can't be sure of stays in the list with a mark, after the sure ones.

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
    /// The places of the list, each with whether it is unclear.
    async fn marks(&self, query: Value) -> Result<Vec<(String, bool)>, Box<dyn Error>> {
        let jobs = self.jobs(query).await?;
        let mark = |job: &Value| {
            Some((
                job["location"].as_str()?.to_owned(),
                job["is_place_unclear"].as_bool()?,
            ))
        };
        Ok(jobs.iter().filter_map(mark).collect())
    }
}

fn marked(rows: &[(&str, bool)]) -> Vec<(String, bool)> {
    rows.iter()
        .map(|(place, is_unclear)| ((*place).to_owned(), *is_unclear))
        .collect()
}

#[tokio::test]
async fn r5_37_a_job_with_an_unclear_place_comes_after_the_sure_ones_in_every_order() -> Outcome {
    let app = of_5_pilots().await?;
    let newest = [
        ("Pune, India", false),
        ("Pune", false),
        ("Koregaon Heights", true),
        ("India", true),
    ];
    let oldest = [
        ("Pune", false),
        ("Pune, India", false),
        ("India", true),
        ("Koregaon Heights", true),
    ];
    for sort in ["best_match", "newest"] {
        assert_eq!(
            app.marks(json!({ "sort": sort })).await?,
            marked(&newest),
            "{sort}"
        );
    }
    let reversed = json!({ "sort": "newest", "reversed": true });
    assert_eq!(app.marks(reversed).await?, marked(&oldest));
    assert_eq!(
        app.marks(json!({ "tab": "left_out" })).await?,
        marked(&[("Berlin", false)])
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
        app.marks(sure).await?,
        marked(&[("Pune, India", false), ("Pune", false)])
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
    let marks = app.marks(json!({})).await?;
    assert_eq!(
        marks,
        marked(&[
            ("India", false),
            ("Pune, India", false),
            ("Pune", false),
            ("Koregaon Heights", true)
        ])
    );
    app.call("prefs.save", json!({ "places": [] })).await?;
    let marks = app.marks(json!({})).await?;
    assert!(marks.iter().all(|(_, is_unclear)| !is_unclear), "{marks:?}");
    assert_eq!(marks.len(), 5);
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
    let berlin = ("Berlin".to_owned(), false);
    assert!(app.marks(json!({})).await?.contains(&berlin));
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
    assert_eq!(app.marks(json!({})).await?, marked(&[("India", true)]));
    Ok(())
}
