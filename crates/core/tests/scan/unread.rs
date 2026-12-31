//! A job with a wanted title is in the list or under "Left out", also when its page fails, when its board gives
//! little text, or when the app left its text on the board.

use super::left_out::{
    BAMBOO, BAMBOO_API, BAMBOO_PAGE, at, bamboo_list, bamboo_page, bamboo_text, berlin, with,
};
use super::*;

const LITTLE: &str = "Fly planes.";
const SMART_API: &str = "api.smartrecruiters.com/v1/companies/acme/postings?limit=100&offset=0";
const SMART_PAGE: &str = "api.smartrecruiters.com/v1/companies/acme/postings/7";

impl App {
    /// 1 pilot in Pune, whose page answers `page`.
    async fn with_a_page(page: Page) -> Result<Self, Box<dyn Error>> {
        let boards = Boards::default();
        boards.set(BAMBOO_API, bamboo_list("Pune"));
        boards.set(BAMBOO_PAGE, page);
        Self::wanting_a_pilot(boards, BAMBOO).await
    }

    fn pages_read(&self) -> usize {
        let paths = self.server.paths();
        let pages = paths.iter().filter(|path| path.ends_with("/detail"));
        pages.count()
    }

    /// The only job of a tab, and what its row says of its text: why it has none, and whether it says too little.
    async fn row_in(&self, tab: &str) -> Result<(String, Value, Value), Box<dyn Error>> {
        let jobs = self.jobs(json!({ "tab": tab })).await?;
        let [job] = &jobs[..] else {
            return Err(format!("{} jobs in {tab}, not 1", jobs.len()).into());
        };
        let place = job["location"].as_str().unwrap_or_default().to_owned();
        Ok((
            place,
            job["text_error"].clone(),
            job["is_text_short"].clone(),
        ))
    }

    async fn to_score(&self) -> Result<usize, Box<dyn Error>> {
        let list = self.call("jobs.list", json!({})).await?;
        Ok(list["to_score"].as_array().ok_or("no ids")?.len())
    }
}

#[tokio::test]
async fn r5_2_a_job_whose_page_fails_or_says_little_is_in_the_list_and_says_why() -> Outcome {
    for (say, page, error, is_short) in [
        ("404", Page::Status(404), json!("posting_closed"), false),
        ("410", Page::Status(410), json!("posting_closed"), false),
        ("500", Page::Status(500), json!("board_unreadable"), false),
        ("403", Page::Status(403), json!("board_refused"), false),
        (
            "{",
            Page::Text("{".into()),
            json!("board_unreadable"),
            false,
        ),
        (
            "no text",
            bamboo_text("Pune", " "),
            json!("posting_empty"),
            false,
        ),
        ("11 letters", bamboo_text("Pune", LITTLE), Value::Null, true),
    ] {
        let app = App::with_a_page(page).await?;
        let row = ("Pune".to_owned(), error, json!(is_short));
        assert_eq!(app.row_in("all").await?, row, "{say}");
        assert_eq!(app.to_score().await?, 0, "{say}");
        let last = app.followed().await?[0]["last_read"].clone();
        assert_eq!(last["not_wanted"], 0, "{say}");
        app.scan().await?;
        assert_eq!(app.pages_read(), 1, "{say}: 1 try a day");

        app.boards.set(BAMBOO_PAGE, bamboo_page("Pune"));
        app.seam.move_wall(DAY);
        app.scan().await?;
        let whole = ("Pune".to_owned(), Value::Null, json!(false));
        assert_eq!(app.row_in("all").await?, whole, "{say}, a day later");
        assert_eq!(app.to_score().await?, 1, "{say}, a day later");
    }
    Ok(())
}

#[tokio::test]
async fn r5_2_a_job_whose_text_loads_when_the_user_opens_it_no_longer_says_that_it_failed()
-> Outcome {
    let app = App::with_a_page(Page::Status(500)).await?;
    app.boards.set(BAMBOO_PAGE, bamboo_page("Pune"));
    let id = app.first_in("all").await?["id"].clone();
    app.call("jobs.read", json!({ "id": id })).await?;
    let whole = ("Pune".to_owned(), Value::Null, json!(false));
    assert_eq!(app.row_in("all").await?, whole);
    Ok(())
}

#[tokio::test]
async fn r5_2_a_page_with_no_text_or_little_text_in_an_unwanted_place_puts_its_job_under_left_out()
-> Outcome {
    for (text, error, is_short) in [
        (" ", json!("posting_empty"), false),
        (LITTLE, Value::Null, false),
        (DUTIES, Value::Null, false),
    ] {
        let boards = Boards::default();
        boards.set(BAMBOO_API, bamboo_list(""));
        boards.set(BAMBOO_PAGE, bamboo_text("Berlin", text));
        let app = App::wanting_a_pilot(boards, BAMBOO).await?;
        assert_eq!(app.places_in("all").await?, [""; 0], "{text}");
        let row = ("Berlin".to_owned(), error, json!(is_short));
        assert_eq!(app.row_in("left_out").await?, row, "{text}");
    }
    Ok(())
}

#[tokio::test]
async fn r5_2_a_job_with_little_text_on_a_board_that_lists_each_text_is_in_the_list() -> Outcome {
    let saying = |text: &str| [with(at(1, "Pilot", "Pune"), "content", json!(text))];
    let row = |error: Value, is_short: bool| ("Pune".to_owned(), error, json!(is_short));
    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &saying(LITTLE));
    let app = App::wanting_a_pilot(boards, GREENHOUSE).await?;
    assert_eq!(app.row_in("all").await?, row(Value::Null, true));
    assert_eq!(app.first_in("all").await?["description"], LITTLE);

    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &saying(" "));
    let app = App::wanting_a_pilot(boards, GREENHOUSE).await?;
    let empty = row(json!("posting_empty"), false);
    assert_eq!(app.row_in("all").await?, empty);
    app.boards.list(GREENHOUSE_API, &saying(DUTIES));
    app.scan().await?;
    assert_eq!(app.row_in("all").await?, row(Value::Null, false));
    Ok(())
}

#[tokio::test]
async fn a_job_keeps_the_text_it_has_when_its_page_now_says_little_or_nothing() -> Outcome {
    for page in [
        bamboo_text("Pune", LITTLE),
        bamboo_text("Pune", ""),
        Page::Status(500),
    ] {
        let app = App::with_a_page(bamboo_page("Pune")).await?;
        let before = app.first_in("all").await?;
        app.boards.set(BAMBOO_PAGE, page);
        app.seam.move_wall(DAY);
        app.scan().await?;
        let after = app.first_in("all").await?;
        assert_eq!(app.pages_read(), 2);
        assert_eq!(after["description"], before["description"]);
        let row = ("Pune".to_owned(), Value::Null, json!(false));
        assert_eq!(app.row_in("all").await?, row, "it has a text");
    }
    Ok(())
}

#[tokio::test]
async fn an_excluded_word_in_a_text_that_stayed_on_the_board_takes_the_job_out_of_the_list()
-> Outcome {
    let boards = Boards::default();
    let text = json!(format!("{DUTIES} You hold a security clearance."));
    boards.list(
        GREENHOUSE_API,
        &[with(at(2, "Pilot", "Berlin"), "content", text)],
    );
    let app = App::wanting_a_pilot(boards, GREENHOUSE).await?;
    app.call("prefs.save", berlin()).await?;
    let word = json!({ "exclude_keywords": ["security clearance"] });
    app.call("prefs.save", word).await?;
    assert_eq!(app.places_in("all").await?, ["Berlin"], "no text to judge");
    app.scan().await?;
    assert_eq!(app.places_in("all").await?, [""; 0]);
    assert_eq!(app.first_in("left_out").await?["misses"], "keyword");
    app.call("prefs.save", json!({ "exclude_keywords": [] }))
        .await?;
    assert_eq!(app.to_score().await?, 1, "the app has its text");
    Ok(())
}

#[tokio::test]
async fn a_job_whose_page_named_the_place_that_the_user_wants_now_gets_its_text_at_the_next_scan()
-> Outcome {
    let boards = Boards::default();
    boards.set(BAMBOO_API, bamboo_list(""));
    boards.set(BAMBOO_PAGE, bamboo_page("Berlin"));
    let app = App::wanting_a_pilot(boards, BAMBOO).await?;
    app.scan().await?;
    assert_eq!(app.pages_read(), 1, "a left-out job waits a day");
    app.call("prefs.save", berlin()).await?;
    assert_eq!(app.to_score().await?, 0);
    app.scan().await?;
    assert_eq!(app.to_score().await?, 1);
    app.scan().await?;
    assert_eq!(app.pages_read(), 2);
    Ok(())
}

#[tokio::test]
async fn a_job_that_grew_old_in_the_list_while_its_page_failed_still_gets_its_text() -> Outcome {
    let posted = |page: Page| {
        let boards = Boards::default();
        let job = json!({
            "id": "7", "name": "Pilot", "releasedDate": "2026-12-20T00:00:00Z",
            "location": { "fullLocation": "Pune" },
        });
        let list = json!({ "totalFound": 1, "content": [job] });
        boards.set(SMART_API, Page::Text(list.to_string()));
        boards.set(SMART_PAGE, page);
        boards
    };
    let app = App::open(posted(Page::Status(500))).await?;
    app.follow(&["https://jobs.smartrecruiters.com/acme"])
        .await?;
    app.call("prefs.save", json!({ "freshness_days": 14 }))
        .await?;
    app.scan().await?;
    assert_eq!(app.places_in("all").await?, ["Pune"]);
    let text = json!({ "jobAd": { "sections": { "jobDescription": { "text": DUTIES } } } });
    app.boards.set(SMART_PAGE, Page::Text(text.to_string()));
    app.seam.move_wall(20 * DAY);
    app.scan().await?;
    assert_eq!(app.places_in("all").await?, ["Pune"]);
    assert_eq!(app.to_score().await?, 1);
    Ok(())
}
