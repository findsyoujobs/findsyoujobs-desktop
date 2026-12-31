//! The jobs that have a wanted title and miss another part of the search: a scan keeps each one under "Left out",
//! with no text, and the app reads the text from the board when the user opens the job or brings it back.

use findsyoujobs_store::Connection;

use super::*;

const PUBLISHED: &str = "2026-12-20T00:00:00Z";
pub const BAMBOO: &str = "https://acme.bamboohr.com/careers";
pub const BAMBOO_API: &str = "acme.bamboohr.com/careers/list";
pub const BAMBOO_PAGE: &str = "acme.bamboohr.com/careers/7/detail";

pub fn place(id: u32, label: &str, kind: &str) -> Value {
    json!({ "places": [{ "geonames_id": id, "label": label, "kind": kind }] })
}

pub fn pune() -> Value {
    place(1_259_229, "Pune", "city")
}

pub fn berlin() -> Value {
    place(2_950_159, "Berlin", "city")
}

pub fn at(number: u32, title: &str, place: &str) -> Value {
    greenhouse_job(number, title, place, PUBLISHED)
}

pub fn with(mut job: Value, field: &str, value: Value) -> Value {
    job[field] = value;
    job
}

pub fn bamboo_list(city: &str) -> Page {
    let listed = json!({ "id": "7", "jobOpeningName": "Pilot", "location": { "city": city } });
    Page::Text(json!({ "result": [listed] }).to_string())
}

pub fn bamboo_page(city: &str) -> Page {
    bamboo_text(city, DUTIES)
}

pub fn bamboo_text(city: &str, text: &str) -> Page {
    let opening = json!({ "description": text, "location": { "city": city } });
    Page::Text(json!({ "result": { "jobOpening": opening } }).to_string())
}

impl App {
    /// An app that follows `followed` and wants a pilot in Pune, after 1 scan.
    pub async fn wanting_a_pilot(boards: Boards, followed: &str) -> Result<Self, Box<dyn Error>> {
        let app = Self::open(boards).await?;
        app.follow(&[followed]).await?;
        app.call("prefs.save", json!({ "titles": ["Pilot"] }))
            .await?;
        app.call("prefs.save", pune()).await?;
        app.scan().await?;
        Ok(app)
    }

    /// 1 pilot in Pune and 1 in Berlin, on a board that lists each text.
    pub async fn of_2_pilots() -> Result<Self, Box<dyn Error>> {
        let boards = Boards::default();
        let jobs = [at(1, "Pilot", "Pune, India"), at(2, "Pilot", "Berlin")];
        boards.list(GREENHOUSE_API, &jobs);
        Self::wanting_a_pilot(boards, GREENHOUSE).await
    }

    pub async fn places_in(&self, tab: &str) -> Result<Vec<String>, Box<dyn Error>> {
        let jobs = self.jobs(json!({ "tab": tab })).await?;
        let mut places: Vec<_> = jobs
            .iter()
            .filter_map(|job| job["location"].as_str())
            .map(str::to_owned)
            .collect();
        places.sort();
        Ok(places)
    }

    pub async fn first_in(&self, tab: &str) -> Result<Value, Box<dyn Error>> {
        let jobs = self.jobs(json!({ "tab": tab })).await?;
        let first = jobs.first().ok_or(format!("no job in {tab}"))?;
        Ok(self.call("jobs.get", json!({ "id": first["id"] })).await?)
    }

    async fn code_of(&self, action: &str, id: &Value) -> Option<ErrorCode> {
        let answer = self.call(action, json!({ "id": id })).await;
        answer.err().map(|error| error.code())
    }

    /// How often the scans and the reads wrote new words of a job, by its place.
    async fn versions(&self) -> Result<Vec<(String, u32)>, Box<dyn Error>> {
        let read = |db: &Connection| {
            let sql = "SELECT location_text, posting_version FROM jobs ORDER BY location_text";
            let mut rows = db.prepare(sql)?;
            let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok(rows.collect::<Result<_, _>>()?)
        };
        Ok(self.ctx.store.read(read).await?)
    }
}

#[tokio::test]
async fn r5_10_the_list_and_left_out_hold_every_posting_with_a_wanted_title() -> Outcome {
    let boards = Boards::default();
    let pay = "<div class=\"title\">Pay</div><div class=\"pay-range\">$50,000 to $60,000 USD</div>";
    let intern = json!([{ "name": "Employment Type", "value": "Internship" }]);
    let jobs = [
        at(1, "Pilot", "Pune, India"),
        at(2, "Pilot, no place", ""),
        at(3, "Pilot, place", "Berlin, Germany"),
        with(
            at(4, "Pilot, company", "Pune"),
            "company_name",
            json!("Initech"),
        ),
        with(
            at(5, "Pilot, keyword", "Pune"),
            "content",
            json!(format!("{DUTIES} You hold a security clearance.")),
        ),
        at(6, "Pilot, workplace", "Hybrid - Pune"),
        with(at(7, "Pilot, job_type", "Pune"), "metadata", intern),
        with(
            at(8, "Pilot, pay", "Pune"),
            "content",
            json!(format!("{DUTIES}{pay}")),
        ),
        with(
            at(9, "Pilot, age", "Pune"),
            "first_published",
            json!("2026-11-01T00:00:00Z"),
        ),
        at(10, "Baker", "Pune, India"),
        at(11, "Baker", "Berlin, Germany"),
    ];
    boards.list(GREENHOUSE_API, &jobs);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    let search = json!({
        "titles": ["Pilot"],
        "places": pune()["places"],
        "workplaces": ["remote", "onsite"],
        "job_types": ["full_time"],
        "pay_floor": { "amount": 100_000, "currency": "USD" },
        "freshness_days": 14,
        "exclude_companies": ["Initech"],
        "exclude_keywords": ["security clearance"],
    });
    app.call("prefs.save", search).await?;
    for scan in ["the first scan", "the next one"] {
        app.scan().await?;
        let listed: BTreeSet<_> = app.titles(json!({})).await?.into_iter().collect();
        assert_eq!(
            listed,
            BTreeSet::from(["Pilot", "Pilot, no place"].map(str::to_owned)),
            "{scan}"
        );
        let left_out = app.jobs(json!({ "tab": "left_out" })).await?;
        for job in &left_out {
            let misses = job["misses"].as_str().unwrap_or("nothing");
            assert_eq!(job["title"], format!("Pilot, {misses}"), "{scan}");
        }
        let matches = jobs.iter().filter(|job| job["title"] != "Baker").count();
        assert_eq!(listed.len() + left_out.len(), matches, "{scan}");
        let last = app.followed().await?[0]["last_read"].clone();
        assert_eq!(last["not_wanted"], jobs.len() - listed.len(), "{scan}");
    }
    Ok(())
}

#[tokio::test]
async fn r5_10_a_changed_search_moves_the_stored_jobs_both_ways_with_no_new_scan() -> Outcome {
    let boards = Boards::default();
    let hired = |kind: &str| json!([{ "name": "Employment Type", "value": kind }]);
    let jobs = [
        with(
            at(1, "Pilot", "Pune, India"),
            "metadata",
            hired("Full-time"),
        ),
        with(at(2, "Pilot", "Berlin"), "metadata", hired("Internship")),
        with(
            at(3, "Pilot", "Sydney"),
            "first_published",
            json!("2026-12-01T00:00:00Z"),
        ),
    ];
    boards.list(GREENHOUSE_API, &jobs);
    let app = App::wanting_a_pilot(boards, GREENHOUSE).await?;
    let asked = app.server.paths().len();
    for (change, listed, left_out) in [
        (json!({}), vec!["Pune, India"], vec!["Berlin", "Sydney"]),
        (berlin(), vec!["Berlin"], vec!["Pune, India", "Sydney"]),
        (
            json!({ "places": [] }),
            vec!["Berlin", "Pune, India", "Sydney"],
            vec![],
        ),
        (
            json!({ "job_types": ["full_time"] }),
            vec!["Pune, India", "Sydney"],
            vec!["Berlin"],
        ),
        (
            json!({ "freshness_days": 14 }),
            vec!["Pune, India"],
            vec!["Berlin", "Sydney"],
        ),
        (
            json!({ "freshness_days": 30 }),
            vec!["Pune, India", "Sydney"],
            vec!["Berlin"],
        ),
        (
            json!({ "job_types": ["full_time", "internship"] }),
            vec!["Berlin", "Pune, India", "Sydney"],
            vec![],
        ),
    ] {
        app.call("prefs.save", change.clone()).await?;
        assert_eq!(app.places_in("all").await?, listed, "{change}");
        assert_eq!(app.places_in("left_out").await?, left_out, "{change}");
    }
    assert_eq!(
        app.server.paths().len(),
        asked,
        "a change of the search asks no board"
    );
    app.seam.move_wall(20 * DAY);
    app.call("prefs.save", json!({ "freshness_days": 14 }))
        .await?;
    let all = app.places_in("all").await?;
    assert_eq!(
        all,
        ["Berlin", "Pune, India"],
        "a job that grew old in the list stays"
    );
    Ok(())
}

#[tokio::test]
async fn r5_10_the_text_of_a_left_out_job_is_read_when_the_user_opens_it_and_only_once() -> Outcome
{
    let app = App::of_2_pilots().await?;
    let listed = app.first_in("all").await?;
    assert_eq!(
        (&listed["is_unread"], &listed["misses"]),
        (&json!(false), &Value::Null)
    );
    let left_out = app.first_in("left_out").await?;
    assert_eq!(left_out["misses"], "place");
    assert_eq!(
        (&left_out["is_unread"], &left_out["description"]),
        (&json!(true), &json!(""))
    );
    app.scan().await?;
    assert_eq!(
        app.first_in("left_out").await?["is_unread"],
        true,
        "no scan reads it"
    );
    let first = [("Berlin".to_owned(), 1), ("Pune, India".to_owned(), 1)];
    assert_eq!(app.versions().await?, first, "no scan writes it again");

    let asked = app.server.paths().len();
    let id = json!({ "id": left_out["id"] });
    let opened = app.call("jobs.read", id.clone()).await?;
    let text = opened["description"].as_str().unwrap_or_default();
    assert!(text.contains("billing service"), "{text}");
    assert_eq!(
        (&opened["is_unread"], &opened["misses"]),
        (&json!(false), &json!("place"))
    );
    assert_eq!(app.server.paths().len(), asked + 1);
    assert_eq!(app.call("jobs.read", id).await?, opened);
    assert_eq!(
        app.call("jobs.read", json!({ "id": listed["id"] })).await?,
        listed
    );
    assert_eq!(
        app.server.paths().len(),
        asked + 1,
        "the app has both texts"
    );
    app.scan().await?;
    let kept = app.first_in("left_out").await?;
    assert_eq!(
        kept["description"], opened["description"],
        "a scan leaves the text"
    );
    let words = app
        .titles(json!({ "tab": "left_out", "search": "billing" }))
        .await?;
    assert_eq!(words, ["Pilot"]);
    Ok(())
}

#[tokio::test]
async fn r5_10_the_text_of_a_left_out_job_comes_from_its_own_page_on_a_board_with_pages() -> Outcome
{
    let boards = Boards::default();
    boards.set(BAMBOO_API, bamboo_list("Berlin"));
    boards.set(BAMBOO_PAGE, bamboo_page("Berlin"));
    let app = App::wanting_a_pilot(boards, BAMBOO).await?;
    app.seam.move_wall(DAY);
    app.scan().await?;
    let is_page = |path: &String| path.ends_with("/detail");
    assert!(
        !app.server.paths().iter().any(is_page),
        "a scan reads no page of it"
    );
    let left_out = app.first_in("left_out").await?;
    let opened = app
        .call("jobs.read", json!({ "id": left_out["id"] }))
        .await?;
    assert_eq!(opened["is_unread"], false);
    assert_eq!(opened["title"], "Pilot");
    let paths = app.server.paths();
    assert_eq!(paths.iter().filter(|path| is_page(path)).count(), 1);
    assert_eq!(paths.last().filter(|path| is_page(path)), paths.last());
    Ok(())
}

#[tokio::test]
async fn r5_10_a_page_that_names_a_wanted_place_brings_its_job_into_the_list() -> Outcome {
    let boards = Boards::default();
    boards.set(BAMBOO_API, bamboo_list("Berlin"));
    boards.set(BAMBOO_PAGE, bamboo_page("Pune"));
    let app = App::wanting_a_pilot(boards, BAMBOO).await?;
    let left_out = app.first_in("left_out").await?;
    let opened = app
        .call("jobs.read", json!({ "id": left_out["id"] }))
        .await?;
    assert_eq!(
        (&opened["location"], &opened["misses"]),
        (&json!("Pune"), &Value::Null)
    );
    assert_eq!(app.places_in("all").await?, ["Pune"]);
    assert_eq!(app.places_in("left_out").await?, [""; 0]);
    Ok(())
}

#[tokio::test]
async fn r5_10_the_text_of_a_posting_that_is_gone_fails_by_name_and_moves_nothing() -> Outcome {
    let app = App::of_2_pilots().await?;
    let id = app.first_in("left_out").await?["id"].clone();
    app.boards
        .list(GREENHOUSE_API, &[at(1, "Pilot", "Pune, India")]);
    let closed = Some(ErrorCode::PostingClosed);
    assert_eq!(app.code_of("jobs.read", &id).await, closed);
    assert_eq!(app.code_of("jobs.restore", &id).await, closed);
    assert_eq!(app.places_in("left_out").await?, ["Berlin"]);
    let empty = with(at(2, "Pilot", "Berlin"), "content", json!(" "));
    app.boards.list(GREENHOUSE_API, &[empty]);
    assert_eq!(
        app.code_of("jobs.read", &id).await,
        Some(ErrorCode::PostingEmpty)
    );
    app.boards.set(GREENHOUSE_API, Page::Status(500));
    assert_eq!(
        app.code_of("jobs.read", &id).await,
        Some(ErrorCode::BoardUnreadable)
    );
    assert_eq!(
        app.code_of("jobs.read", &json!("none")).await,
        Some(ErrorCode::UnknownJob)
    );

    let boards = Boards::default();
    boards.set(BAMBOO_API, bamboo_list("Berlin"));
    let app = App::wanting_a_pilot(boards, BAMBOO).await?;
    let id = app.first_in("left_out").await?["id"].clone();
    assert_eq!(
        app.code_of("jobs.read", &id).await,
        closed,
        "its page answers 404"
    );
    Ok(())
}

/// The row then says "Posting did not load", as it does after a scan. A board that does not answer says nothing of the
/// posting.
#[tokio::test]
async fn r5_2_a_posting_that_fails_on_a_click_keeps_its_reason_until_the_app_has_the_text()
-> Outcome {
    let boards = Boards::default();
    boards.set(BAMBOO_API, bamboo_list("Berlin"));
    let app = App::wanting_a_pilot(boards, BAMBOO).await?;
    let id = app.first_in("left_out").await?["id"].clone();
    for (page, code, kept) in [
        (Page::Cut, ErrorCode::BoardUnreachable, Value::Null),
        (
            Page::Status(404),
            ErrorCode::PostingClosed,
            json!("posting_closed"),
        ),
        (
            Page::Status(500),
            ErrorCode::BoardUnreadable,
            json!("board_unreadable"),
        ),
        (
            Page::Cut,
            ErrorCode::BoardUnreachable,
            json!("board_unreadable"),
        ),
        (
            bamboo_text("Berlin", ""),
            ErrorCode::PostingEmpty,
            json!("posting_empty"),
        ),
    ] {
        app.boards.set(BAMBOO_PAGE, page);
        assert_eq!(app.code_of("jobs.read", &id).await, Some(code));
        let row = app.jobs(json!({ "tab": "left_out" })).await?.remove(0);
        assert_eq!(row["text_error"], kept);
    }
    app.boards.set(BAMBOO_PAGE, bamboo_page("Berlin"));
    app.call("jobs.read", json!({ "id": id })).await?;
    let row = app.jobs(json!({ "tab": "left_out" })).await?.remove(0);
    assert_eq!(row["text_error"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn r5_10_a_left_out_job_that_failed_on_a_click_still_follows_its_board_to_a_wanted_place()
-> Outcome {
    let boards = Boards::default();
    boards.set(BAMBOO_API, bamboo_list("Berlin"));
    boards.set(BAMBOO_PAGE, Page::Status(500));
    let app = App::wanting_a_pilot(boards, BAMBOO).await?;
    let id = app.first_in("left_out").await?["id"].clone();
    let failed = Some(ErrorCode::BoardUnreadable);
    assert_eq!(app.code_of("jobs.read", &id).await, failed);
    app.boards.set(BAMBOO_API, bamboo_list("Pune"));
    app.scan().await?;
    assert_eq!(app.places_in("all").await?, ["Pune"]);
    Ok(())
}

#[tokio::test]
async fn r5_10_a_job_the_user_brings_back_stays_in_the_list_whatever_the_search_says() -> Outcome {
    let app = App::of_2_pilots().await?;
    let id = json!({ "id": app.first_in("left_out").await?["id"] });
    let back = app.call("jobs.restore", id.clone()).await?;
    assert_eq!(
        (&back["misses"], &back["is_unread"]),
        (&Value::Null, &json!(false))
    );
    let both = ["Berlin", "Pune, India"];
    assert_eq!(app.places_in("all").await?, both);
    assert_eq!(app.places_in("left_out").await?, [""; 0]);
    app.scan().await?;
    app.call("prefs.save", json!({ "exclude_companies": ["Nobody"] }))
        .await?;
    assert_eq!(
        app.places_in("all").await?,
        both,
        "neither a scan nor a new search moves it"
    );
    app.call("jobs.trash", id.clone()).await?;
    assert_eq!(app.places_in("all").await?, ["Pune, India"]);
    app.call("jobs.restore", id).await?;
    assert_eq!(app.places_in("all").await?, both);
    Ok(())
}

#[tokio::test]
async fn r5_10_a_left_out_job_that_leaves_the_trash_goes_back_to_left_out() -> Outcome {
    let app = App::of_2_pilots().await?;
    let id = json!({ "id": app.first_in("left_out").await?["id"] });
    let asked = app.server.paths().len();
    app.call("jobs.trash", id.clone()).await?;
    assert_eq!(app.places_in("left_out").await?, [""; 0]);
    let restored = app.call("jobs.restore", id).await?;
    assert_eq!(
        (&restored["trashed_at"], &restored["misses"]),
        (&Value::Null, &json!("place"))
    );
    assert_eq!(app.places_in("left_out").await?, ["Berlin"]);
    assert_eq!(app.server.paths().len(), asked, "the trash needs no text");
    Ok(())
}

#[tokio::test]
async fn r5_10_the_next_scan_reads_the_text_of_a_job_that_a_new_search_brought_in() -> Outcome {
    let boards = Boards::default();
    boards.set(BAMBOO_API, bamboo_list("Berlin"));
    boards.set(BAMBOO_PAGE, bamboo_page("Berlin"));
    boards.list(GREENHOUSE_API, &[at(2, "Pilot", "Berlin")]);
    let app = App::wanting_a_pilot(boards, BAMBOO).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    app.call("prefs.save", berlin()).await?;
    let to_score = async |app: &App| -> Result<usize, Box<dyn Error>> {
        let list = app.call("jobs.list", json!({})).await?;
        Ok(list["to_score"].as_array().ok_or("no ids")?.len())
    };
    assert_eq!(app.places_in("all").await?, ["Berlin", "Berlin"]);
    assert_eq!(to_score(&app).await?, 0, "a job with no text gets no score");
    app.scan().await?;
    assert_eq!(to_score(&app).await?, 2);
    app.scan().await?;
    let pages = app.server.paths();
    let pages = pages.iter().filter(|path| path.ends_with("/detail"));
    assert_eq!(pages.count(), 1, "the page is read once a day");
    Ok(())
}

#[tokio::test]
async fn r5_16_a_left_out_job_with_no_text_goes_when_its_board_drops_it() -> Outcome {
    let boards = Boards::default();
    let opened = at(2, "Pilot", "Berlin");
    let unopened = at(3, "Pilot", "Sydney");
    let trashed = at(4, "Pilot", "Oslo");
    let unreadable = at(5, "Second Pilot", "Lagos");
    boards.list(GREENHOUSE_API, &[opened, unopened, trashed, unreadable]);
    let app = App::wanting_a_pilot(boards, GREENHOUSE).await?;
    for job in app.jobs(json!({ "tab": "left_out" })).await? {
        let id = json!({ "id": job["id"] });
        match job["location"].as_str() {
            Some("Berlin") => app.call("jobs.read", id).await?,
            Some("Oslo") => app.call("jobs.trash", id).await?,
            _ => Value::Null,
        };
    }
    app.boards.list(
        GREENHOUSE_API,
        &[json!({ "title": "Second Pilot" }), at(1, "Pilot", "Pune")],
    );
    app.seam.move_wall(1);
    app.scan().await?;
    assert_eq!(
        app.places_in("closed").await?,
        ["Berlin"],
        "the user read this one"
    );
    assert_eq!(app.places_in("trashed").await?, ["Oslo"]);
    assert_eq!(
        app.places_in("left_out").await?,
        ["Lagos"],
        "the board still lists it"
    );
    assert_eq!(app.versions().await?.len(), 4);
    Ok(())
}

#[tokio::test]
async fn r5_9_a_left_out_job_is_no_duplicate_of_a_job_in_the_list() -> Outcome {
    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &[at(1, "Pilot", "Pune, India")]);
    boards.list(LEVER_API, &[lever_job("a", "Pilot", "Berlin", NOW - DAY)]);
    let app = App::wanting_a_pilot(boards, GREENHOUSE).await?;
    app.follow(&[LEVER]).await?;
    app.call("prefs.save", json!({ "places": [] })).await?;
    app.scan().await?;
    let twins = app.first_in("all").await?["duplicates"].clone();
    assert_eq!(twins.as_array().map(Vec::len), Some(1));
    app.call("prefs.save", pune()).await?;
    let listed = app.first_in("all").await?;
    assert_eq!(listed["duplicates"], json!([]));
    assert_eq!(app.jobs(json!({})).await?[0]["is_duplicate"], false);
    Ok(())
}

#[tokio::test]
async fn r5_10_a_list_does_not_write_over_what_the_page_of_a_left_out_job_said() -> Outcome {
    let boards = Boards::default();
    boards.set(BAMBOO_API, bamboo_list(""));
    boards.set(BAMBOO_PAGE, bamboo_page("Berlin"));
    let app = App::wanting_a_pilot(boards, BAMBOO).await?;
    assert_eq!(app.places_in("left_out").await?, ["Berlin"]);
    app.boards.set(BAMBOO_API, bamboo_list("Munich"));
    app.scan().await?;
    assert_eq!(app.places_in("left_out").await?, ["Berlin"]);
    Ok(())
}

#[tokio::test]
async fn r5_10_2_jobs_in_1_place_are_judged_each_by_its_own_workplace() -> Outcome {
    let boards = Boards::default();
    let jobs = [
        at(1, "Pilot", "Berlin"),
        with(
            at(2, "Remote Pilot", "Berlin"),
            "metadata",
            json!([{ "name": "Workplace Type", "value": "Remote" }]),
        ),
    ];
    boards.list(GREENHOUSE_API, &jobs);
    let app = App::wanting_a_pilot(boards, GREENHOUSE).await?;
    let remote =
        json!({ "places": [{ "geonames_id": null, "label": "Remote", "kind": "remote" }] });
    app.call("prefs.save", remote).await?;
    assert_eq!(app.titles(json!({})).await?, ["Remote Pilot"]);
    let left_out = app.titles(json!({ "tab": "left_out" })).await?;
    assert_eq!(left_out, ["Pilot"]);
    Ok(())
}

#[tokio::test]
async fn r5_16_a_left_out_job_with_an_application_stays_when_its_board_drops_it() -> Outcome {
    let app = App::of_2_pilots().await?;
    let left_out = app.first_in("left_out").await?;
    let application = json!({
        "title": "Pilot", "company": "Acme", "stage": "applied", "applied_at": NOW, "url": left_out["url"],
    });
    app.call("applications.add_manual", application).await?;
    app.boards
        .list(GREENHOUSE_API, &[at(1, "Pilot", "Pune, India")]);
    app.seam.move_wall(1);
    app.scan().await?;
    let kept = app
        .call("jobs.get", json!({ "id": left_out["id"] }))
        .await?;
    assert_eq!(
        (&kept["is_tracked"], &kept["closed_at"]),
        (&json!(true), &json!(NOW + 1))
    );
    Ok(())
}

#[tokio::test]
async fn r5_3_a_page_that_the_user_opened_is_not_read_again_the_same_day() -> Outcome {
    let boards = Boards::default();
    boards.set(BAMBOO_API, bamboo_list("Berlin"));
    boards.set(BAMBOO_PAGE, bamboo_page("Berlin"));
    let app = App::wanting_a_pilot(boards, BAMBOO).await?;
    let id = app.first_in("left_out").await?["id"].clone();
    app.call("jobs.read", json!({ "id": id })).await?;
    let asked = |app: &App| {
        let paths = app.server.paths();
        let pages = paths.iter().filter(|path| path.ends_with("/detail"));
        pages.count()
    };
    app.call("prefs.save", berlin()).await?;
    app.scan().await?;
    assert_eq!(asked(&app), 1);
    app.seam.move_wall(DAY);
    app.scan().await?;
    assert_eq!(asked(&app), 2);
    Ok(())
}

#[tokio::test]
async fn r5_10_the_text_that_the_user_opens_leaves_the_name_of_the_company() -> Outcome {
    let boards = Boards::default();
    boards.list(LEVER_API, &[lever_job("a", "Pilot", "Berlin", NOW - DAY)]);
    let title = "<title>Acme Rockets</title>".to_owned();
    boards.set("jobs.lever.co/acme", Page::Text(title));
    let app = App::wanting_a_pilot(boards, LEVER).await?;
    let left_out = app.first_in("left_out").await?;
    assert_eq!(left_out["company"], "Acme Rockets");
    let opened = app
        .call("jobs.read", json!({ "id": left_out["id"] }))
        .await?;
    assert_eq!(opened["is_unread"], false);
    assert_eq!(opened["company"], "Acme Rockets");
    Ok(())
}

/// A save of the search judges every stored job, so what it writes decides how long it takes.
#[tokio::test]
async fn r5_10_a_save_of_the_search_writes_only_the_jobs_that_move() -> Outcome {
    let boards = Boards::default();
    let jobs: Vec<Value> = (1..=20)
        .map(|number| at(number, "Pilot", if number == 1 { "Berlin" } else { "Pune" }))
        .collect();
    boards.list(GREENHOUSE_API, &jobs);
    let app = App::wanting_a_pilot(boards, GREENHOUSE).await?;
    let written = async || -> Result<i64, Box<dyn Error>> {
        let count =
            |db: &Connection| Ok(db.query_row("SELECT total_changes()", [], |row| row.get(0))?);
        Ok(app.ctx.store.write(count).await?)
    };
    let mut rows = Vec::new();
    for change in [
        pune(),
        json!({ "places": [pune()["places"][0], berlin()["places"][0]] }),
        json!({ "titles": ["Zookeeper"] }),
    ] {
        let before = written().await?;
        app.call("prefs.save", change).await?;
        rows.push(written().await? - before);
    }
    assert_eq!(rows, [1, 2, 21], "the search, and each job that moves");
    Ok(())
}
