//! A job whose place the app can't be sure of stays in the list with a mark, after the sure ones.

use std::env;
use std::time::UNIX_EPOCH;

use findsyoujobs_store::{MIGRATIONS, prefs};

use super::left_out::{BAMBOO, BAMBOO_API, BAMBOO_PAGE, bamboo_list, bamboo_page, bamboo_text};
use super::*;

/// The version of the first build with the "Left out" tab, before any mark for an unclear place.
const BEFORE_MARKS: usize = 22;
/// The version of the last build that kept no place for a Workday job with several places.
const BEFORE_LINKED_PLACES: usize = 28;
const WORKDAY: &str = "https://nvidia.wd5.myworkdayjobs.com/NVIDIAExternalCareerSite";
const WORKDAY_API: &str = "nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/NVIDIAExternalCareerSite";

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
        let names = ["unclear", "unclear_unread", "hidden", "unfiltered"];
        let names = names.map(|name| list[name].clone());
        (list["counts"]["all"].clone(), names)
    };
    assert_eq!(
        numbers(&list),
        (json!(4), [json!(2), json!(0), json!(0), json!(4)])
    );

    let sure = json!({ "hide_unclear_places": true });
    let list = app.call("jobs.list", sure.clone()).await?;
    assert_eq!(
        numbers(&list),
        (json!(2), [json!(2), json!(0), json!(2), json!(4)])
    );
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
async fn r5_35_the_unclear_jobs_of_a_closed_fold_are_not_counted() -> Outcome {
    let app = of_5_pilots().await?;
    app.sql("UPDATE jobs SET posted_at = 0 WHERE location_text = 'India'")
        .await?;
    for (query, all, unclear) in [
        (json!({}), 3, 1),
        (json!({ "shows_older": true }), 4, 2),
        (json!({ "search": "india", "sort": "newest" }), 1, 0),
    ] {
        let list = app.call("jobs.list", query.clone()).await?;
        let counted = (&list["counts"]["all"], &list["unclear"]);
        assert_eq!(counted, (&json!(all), &json!(unclear)), "{query}");
    }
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
async fn r5_37_a_left_out_job_has_no_mark_and_one_from_the_trash_keeps_its_own() -> Outcome {
    let app = of_5_pilots().await?;
    let list = app.jobs(json!({ "search": "koregaon" })).await?;
    let id = json!({ "id": list[0]["id"] });
    app.call("jobs.trash", id.clone()).await?;
    app.call("jobs.restore", id).await?;
    let koregaon = ("Koregaon Heights".to_owned(), "unclear");
    assert!(app.states(json!({})).await?.contains(&koregaon));

    app.call("prefs.save", json!({ "titles": ["Baker"] }))
        .await?;
    let left_out = app.states(json!({ "tab": "left_out" })).await?;
    assert_eq!(left_out.len(), 5);
    assert!(
        left_out.iter().all(|(_, state)| *state == "sure"),
        "{left_out:?}"
    );
    Ok(())
}

/// The scan reads 100 pages of a board, and the last job waits for its page.
#[tokio::test]
async fn r5_37_each_job_has_its_mark_while_the_scan_still_reads_another_board() -> Outcome {
    let boards = Boards::default();
    let jobs = [(1, "India"), (2, "Berlin")]
        .map(|(number, place)| greenhouse_job(number, "Pilot", place, "2026-12-22T00:00:00Z"));
    boards.list(GREENHOUSE_API, &jobs);
    let city = json!({ "city": "Koregaon Heights" });
    let waiting: Vec<Value> = (1..=101)
        .map(|id| json!({ "id": id.to_string(), "jobOpeningName": "Pilot", "location": city }))
        .collect();
    let waiting = json!({ "result": waiting }).to_string();
    boards.set(BAMBOO_API, Page::Text(waiting));
    boards.set(LEVER_API, Page::Never);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, BAMBOO, LEVER]).await?;
    let pune = json!([{ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" }]);
    app.call("prefs.save", json!({ "titles": ["Pilot"], "places": pune }))
        .await?;
    let mut events = app.ctx.events.subscribe();
    app.call("scan.run", json!({})).await?;
    app.heard(&mut events, "2/3/102").await?;
    let states = app.states(json!({ "limit": 200 })).await?;
    assert_eq!(states.len(), 102);
    assert!(
        states.iter().all(|(_, state)| *state == "unclear"),
        "{states:?}"
    );
    assert_eq!(
        app.states(json!({ "tab": "left_out" })).await?,
        are(&[("Berlin", "sure")])
    );
    Ok(())
}

#[tokio::test]
async fn r5_37_the_first_start_after_an_update_judges_every_stored_job_before_any_scan() -> Outcome
{
    let boards = Boards::default();
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..BEFORE_MARKS])?;
    old.write(|db| {
        db.execute_batch(
            r#"UPDATE search_prefs SET titles = '["Pilot"]', places_picked = 1,
                places = '[{"geonames_id": 1259229, "label": "Pune", "kind": "city"}]';
            INSERT INTO jobs (id, canonical_url, title, location_text, description, misses, search_text,
                    source, origin, ingested_at, feed_since)
                SELECT value ->> 0, 'https://acme.example/' || (value ->> 0), 'Pilot', value ->> 1, value ->> 2,
                    value ->> 3, 'pilot', 'greenhouse', 'scan', 1, 1
                FROM json_each('[
                    [1, "Koregaon Heights", "You fly.", null], [2, "India", "You fly.", "place"],
                    [3, "", "", null], [4, "Berlin", "You fly.", null], [5, "Pune, India", "You fly.", null]
                ]');"#,
        )?;
        Ok(())
    })
    .await?;
    old.close()?;
    let server = boards.serve().await?;
    let app = App::on(folder, boards, server, NOW).await?;
    let listed = [
        ("Pune, India", "sure"),
        ("", "unread"),
        ("Koregaon Heights", "unclear"),
        ("India", "unclear"),
    ];
    assert_eq!(app.states(json!({})).await?, are(&listed));
    let left_out = app.jobs(json!({ "tab": "left_out" })).await?;
    let left_out: Vec<_> = left_out
        .iter()
        .map(|job| (&job["location"], &job["misses"]))
        .collect();
    assert_eq!(left_out, [(&json!("Berlin"), &json!("place"))]);
    assert_eq!(app.server.paths(), [""; 0], "the app asked no board");
    Ok(())
}

#[tokio::test]
async fn r5_37_only_the_first_start_of_another_build_judges_the_stored_jobs_again() -> Outcome {
    let app = of_5_pilots().await?;
    app.sql("UPDATE jobs SET is_place_unclear = 1 WHERE location_text = 'Pune'")
        .await?;
    let app = app.restarted(NOW).await?;
    let wrong = ("Pune".to_owned(), "unclear");
    assert!(
        app.states(json!({})).await?.contains(&wrong),
        "the same build"
    );
    let build = app.ctx.store.read(prefs::checked_by).await?;
    let file = env::current_exe()?.metadata()?;
    let written = file.modified()?.duration_since(UNIX_EPOCH)?.as_millis();
    let known = format!("{written} {}", file.len());
    assert_eq!(build, Some(known), "2 builds can have 1 size");

    app.sql("UPDATE search_prefs SET checked_by = 'an older build'")
        .await?;
    let app = app.restarted(NOW).await?;
    let right = ("Pune".to_owned(), "sure");
    assert!(
        app.states(json!({})).await?.contains(&right),
        "another build"
    );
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
    boards.set(BAMBOO_PAGE, Page::Cut);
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

/// The app did read these pages, so "Place not read yet" would be wrong.
#[tokio::test]
async fn r5_37_a_place_is_unclear_when_the_page_of_the_job_fails_or_names_none() -> Outcome {
    for (page, unread) in [
        (Page::Status(500), 1),
        (Page::Status(404), 1),
        (bamboo_page(""), 0),
        (bamboo_text("", "You fly."), 0),
    ] {
        let boards = Boards::default();
        boards.set(BAMBOO_API, bamboo_list(""));
        boards.set(BAMBOO_PAGE, page);
        let app = App::open(boards).await?;
        app.follow(&[BAMBOO]).await?;
        let pune = json!([{ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" }]);
        app.call("prefs.save", json!({ "titles": ["Pilot"], "places": pune }))
            .await?;
        app.scan().await?;
        assert_eq!(app.states(json!({})).await?, are(&[("", "unclear")]));
        let list = app.call("jobs.list", json!({})).await?;
        assert_eq!(list["unclear_unread"], json!(unread));
        let sure = json!({ "hide_unclear_places": true });
        assert_eq!(app.states(sure).await?, are(&[]));
    }
    Ok(())
}

/// Workday lists "2 Locations" and no place. The link names the first one, so the app reads that. The other place may
/// be a wanted one, so no job is left out before the app reads its page. The sure ones have the first pages.
#[tokio::test]
async fn r5_37_a_job_with_several_places_shows_the_one_in_its_link_and_a_wanted_one_is_read_first()
-> Outcome {
    let listed: Vec<Value> = (1..=101)
        .map(|number| {
            let place = if number == 101 {
                "India-Pune"
            } else {
                "Berlin-Germany"
            };
            json!({
                "title": "Pilot",
                "externalPath": format!("/job/{place}/Pilot_{number}"),
                "locationsText": "2 Locations",
            })
        })
        .collect();
    let boards = Boards::default();
    let list = json!({ "total": 101, "jobPostings": listed }).to_string();
    boards.set(&format!("{WORKDAY_API}/jobs"), Page::Text(list));
    let app = App::open(boards).await?;
    app.follow(&[WORKDAY]).await?;
    let pune = json!([{ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" }]);
    app.call("prefs.save", json!({ "titles": ["Pilot"], "places": pune }))
        .await?;
    app.scan().await?;
    let pages = app.server.paths();
    let mut pages = pages.iter().filter(|path| path.contains("/job/"));
    assert!(pages.next().is_some_and(|path| path.contains("India-Pune")));
    assert_eq!(pages.count(), 99);
    let states = app.states(json!({ "limit": 200 })).await?;
    assert_eq!(states.len(), 101);
    assert_eq!(states[..1], are(&[("India Pune; 2 Locations", "sure")]));
    let other = ("Berlin Germany; 2 Locations".to_owned(), "unclear");
    assert!(
        states[1..].iter().all(|state| *state == other),
        "{states:?}"
    );
    Ok(())
}

/// The list of Thomson Reuters says nothing of the places. The link names Zug, and the page can name London beside it.
#[tokio::test]
async fn r5_37_a_place_that_only_the_link_names_leaves_no_job_out() -> Outcome {
    let boards = Boards::default();
    let pages = [
        (1, Some(json!(["London, United Kingdom"]))),
        (2, Some(json!([]))),
        (3, None),
    ];
    let listed = pages.each_ref().map(|(number, _)| {
        json!({ "title": "Pilot", "externalPath": format!("/job/Switzerland-Zug-Zug/Pilot_{number}") })
    });
    let list = json!({ "total": 3, "jobPostings": listed }).to_string();
    boards.set(&format!("{WORKDAY_API}/jobs"), Page::Text(list));
    for (number, more) in pages {
        let page = more.map_or(Page::Cut, |more| {
            let info = json!({
                "jobDescription": "You fly.",
                "location": "Switzerland, Zug, Zug",
                "additionalLocations": more,
            });
            Page::Text(json!({ "jobPostingInfo": info }).to_string())
        });
        boards.set(
            &format!("{WORKDAY_API}/job/Switzerland-Zug-Zug/Pilot_{number}"),
            page,
        );
    }
    let app = App::open(boards).await?;
    app.follow(&[WORKDAY]).await?;
    let london = json!([{ "geonames_id": 2_643_743, "label": "London", "kind": "city" }]);
    app.call(
        "prefs.save",
        json!({ "titles": ["Pilot"], "places": london }),
    )
    .await?;
    let listed = [
        ("Switzerland, Zug, Zug; London, United Kingdom", "sure"),
        ("Switzerland Zug Zug; possibly more locations", "unclear"),
    ];
    let left_out = [("Switzerland, Zug, Zug", "sure")];
    for _ in 0..2 {
        app.scan().await?;
        assert_eq!(app.states(json!({})).await?, are(&listed));
        let left = app.states(json!({ "tab": "left_out" })).await?;
        assert_eq!(left, are(&left_out));
    }
    for (hides, hidden) in [(false, 0), (true, 1)] {
        let list = app
            .call("jobs.list", json!({ "hide_unclear_places": hides }))
            .await?;
        let counts = ["unclear", "unclear_unread", "hidden"].map(|name| list[name].clone());
        assert_eq!(counts, [json!(1), json!(1), json!(hidden)]);
    }
    Ok(())
}

/// Cloudflare gives "Hybrid" as the location and Austin as the office. The text of the job can name London beside it.
#[tokio::test]
async fn r5_37_an_office_beside_a_location_with_no_place_leaves_no_job_out() -> Outcome {
    let boards = Boards::default();
    let places = [
        ("Hybrid", "Austin, TX"),
        ("Hybrid", "London, United Kingdom"),
        ("N/A", "Paris, France"),
        ("Austin, TX", "Austin, TX"),
    ];
    let jobs = (1..).zip(places).map(|(number, (location, office))| {
        let mut job = greenhouse_job(number, "Pilot", location, "2026-12-22T00:00:00Z");
        job["offices"] = json!([{ "name": office }]);
        job
    });
    boards.list(GREENHOUSE_API, &jobs.collect::<Vec<_>>());
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    let london = json!([{ "geonames_id": 2_643_743, "label": "London", "kind": "city" }]);
    let search = json!({ "titles": ["Pilot"], "places": london });
    app.call("prefs.save", search).await?;
    app.scan().await?;
    let mut states = app.states(json!({})).await?;
    states.sort();
    let listed = [
        ("Hybrid (Austin, TX; possibly more locations)", "unclear"),
        (
            "Hybrid (London, United Kingdom; possibly more locations)",
            "sure",
        ),
        ("N/A (Paris, France; possibly more locations)", "unclear"),
    ];
    assert_eq!(states, are(&listed));
    let left = app.states(json!({ "tab": "left_out" })).await?;
    assert_eq!(left, are(&[("Austin, TX", "sure")]));
    Ok(())
}

#[tokio::test]
async fn r5_37_an_update_reads_the_places_that_the_stored_links_name() -> Outcome {
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..BEFORE_LINKED_PLACES])?;
    old.write(|db| {
        db.execute_batch(
            r#"UPDATE search_prefs SET titles = '["Pilot"]', places_picked = 1,
                places = '[{"geonames_id": 1259229, "label": "Pune", "kind": "city"}]';
            INSERT INTO jobs (id, canonical_url, location_text, description, source, title, search_text, origin,
                    ingested_at, feed_since)
                SELECT value ->> 0, value ->> 1, value ->> 2, value ->> 3, value ->> 4, 'Pilot', 'pilot acme', 'scan', 1, 1
                FROM json_each('[
                    [1, "https://acme.wd1.myworkdayjobs.com/Sites/job/India-Pune/Pilot_1", "", "", "workday"],
                    [2, "https://acme.wd1.myworkdayjobs.com/Sites/job/San-Francisco--CA/Pilot_2", "", "", "workday"],
                    [3, "https://acme.wd1.myworkdayjobs.com/Sites/job/California---San-Jose/Pilot_3", "", "", "workday"],
                    [4, "https://acme.wd1.myworkdayjobs.com/Sites/job/SGP_Killiney/Pilot_4", "", "", "workday"],
                    [5, "https://acme.wd1.myworkdayjobs.com/Sites/job/Pilot_5", "", "", "workday"],
                    [6, "https://acme.wd1.myworkdayjobs.com/Sites/job/Berlin/Pilot_6", "Pune, India", "", "workday"],
                    [7, "https://acme.wd1.myworkdayjobs.com/Sites/job/Berlin/Pilot_7", "", "You fly.", "workday"],
                    [8, "https://acme.example/job/Berlin/Pilot_8", "", "", "bamboohr"]
                ]');"#,
        )?;
        Ok(())
    })
    .await?;
    old.close()?;
    let boards = Boards::default();
    let server = boards.serve().await?;
    let app = App::on(folder, boards, server, NOW).await?;
    let mut states = app.states(json!({})).await?;
    states.sort();
    let listed = [
        ("", "unclear"),
        ("", "unread"),
        ("", "unread"),
        ("California - San Jose; possibly more locations", "unclear"),
        ("India Pune; possibly more locations", "sure"),
        ("Pune, India", "sure"),
        ("SGP Killiney; possibly more locations", "unclear"),
        ("San Francisco, CA; possibly more locations", "unclear"),
    ];
    assert_eq!(states, are(&listed));
    let found = app.states(json!({ "search": "san jose" })).await?;
    assert_eq!(found, are(&listed[3..4]));
    let found = app.states(json!({ "search": "acme" })).await?;
    assert_eq!(
        found.len(),
        8,
        "the title and the company stay in the search"
    );
    Ok(())
}

#[tokio::test]
async fn r5_34_with_the_older_jobs_open_the_unclear_ones_still_come_last() -> Outcome {
    let boards = Boards::default();
    let jobs = [
        (1, "Koregaon Heights", "2026-12-23T00:00:00Z"),
        (2, "Pune, India", "2026-12-21T00:00:00Z"),
        (3, "India", "2026-11-23T00:00:00Z"),
        (4, "Pune", "2026-11-20T00:00:00Z"),
    ];
    let jobs = jobs.map(|(number, place, at)| greenhouse_job(number, "Pilot", place, at));
    boards.list(GREENHOUSE_API, &jobs);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    let pune = json!([{ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" }]);
    app.call("prefs.save", json!({ "titles": ["Pilot"], "places": pune }))
        .await?;
    app.scan().await?;
    let closed = [
        ("Pune, India", "sure"),
        ("Koregaon Heights", "unclear"),
        ("Pune", "sure"),
        ("India", "unclear"),
    ];
    assert_eq!(
        app.states(json!({})).await?,
        are(&closed),
        "the older jobs wait in a fold"
    );
    let open = [
        ("Pune, India", "sure"),
        ("Pune", "sure"),
        ("Koregaon Heights", "unclear"),
        ("India", "unclear"),
    ];
    for sort in ["best_match", "newest"] {
        let query = json!({ "shows_older": true, "sort": sort });
        assert_eq!(app.states(query).await?, are(&open), "{sort}");
    }
    let page = json!({ "shows_older": true, "limit": 2 });
    assert_eq!(app.states(page).await?, are(&open[..2]));
    Ok(())
}
