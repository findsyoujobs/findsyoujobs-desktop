//! When a scan reads the page of a job again, on the boards that keep each posting's text on a page of
//! its own.

use super::refresh::{only_job, scored_on};
use super::*;

const BAMBOO: &str = "https://acme.bamboohr.com/careers";
const BAMBOO_API: &str = "acme.bamboohr.com/careers/list";
const NEW_WORDS: &str = "You also run Kafka.";

/// A board as recorded in `fixtures/sources/`, and 1 job whose page was recorded with it.
struct Recorded {
    followed: &'static str,
    list: (&'static str, &'static str),
    page: (&'static str, &'static str),
    /// Words of the posting's text.
    words: &'static str,
}

const BAMBOOHR: Recorded = Recorded {
    followed: "https://thelabnyc.bamboohr.com/careers",
    list: ("thelabnyc.bamboohr.com/careers/list", "bamboohr.json"),
    page: (
        "thelabnyc.bamboohr.com/careers/256/detail",
        "bamboohr-detail.json",
    ),
    words: "Position Summary:",
};
const BREEZY: Recorded = Recorded {
    followed: "https://aimpoint-digital.breezy.hr",
    list: ("aimpoint-digital.breezy.hr/json", "breezy.json"),
    page: (
        "aimpoint-digital.breezy.hr/p/2ba45fb440c2-senior-ai-engineer-2027-us-col",
        "breezy-detail.html",
    ),
    words: "We are not a commodity consulting firm.",
};
const SMARTRECRUITERS: Recorded = Recorded {
    followed: "https://jobs.smartrecruiters.com/Freshworks",
    list: (
        "api.smartrecruiters.com/v1/companies/Freshworks/postings?limit=100&offset=0",
        "smartrecruiters.json",
    ),
    page: (
        "api.smartrecruiters.com/v1/companies/Freshworks/postings/744000163333090",
        "smartrecruiters-detail.json",
    ),
    words: "Software should help a business move as one.",
};
const WORKDAY: Recorded = Recorded {
    followed: "https://nvidia.wd5.myworkdayjobs.com/NVIDIAExternalCareerSite",
    list: (
        "nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/NVIDIAExternalCareerSite/jobs",
        "workday.json",
    ),
    page: (
        "nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/NVIDIAExternalCareerSite/job/Israel-Tel-Aviv/Senior-AI-Networking-Software-Engineer_JR2032317",
        "workday-detail.json",
    ),
    words: "Our Network Codesign",
};

impl App {
    /// How many times the scans asked for a page.
    fn reads_of(&self, page: &str) -> usize {
        let seen = self.server.seen().into_iter();
        seen.filter(|request| format!("{}{}", request.host, request.path) == page)
            .count()
    }

    /// Scans, and returns what the scan did with its only board.
    pub async fn report(&self) -> Result<Value, Box<dyn Error>> {
        self.report_of(&self.scan().await?).await
    }

    /// What the scan that ended with these events did with its only board.
    pub async fn report_of(&self, events: &[Value]) -> Result<Value, Box<dyn Error>> {
        Ok(self.reports_of(events).await?[0].clone())
    }

    /// What the scan that ended with these events did with each of its boards.
    pub async fn reports_of(&self, events: &[Value]) -> Result<Value, Box<dyn Error>> {
        Ok(self.result_of(events).await?["boards"].take())
    }

    /// The whole report of the scan that ended with these events.
    pub async fn result_of(&self, events: &[Value]) -> Result<Value, Box<dyn Error>> {
        assert_eq!(last(events, "state"), "succeeded");
        let sql = "SELECT result FROM operations WHERE kind = 'scan' ORDER BY rowid DESC LIMIT 1";
        let read = |db: &findsyoujobs_store::Connection| {
            Ok(db.query_row(sql, [], |row| row.get::<_, Value>(0))?)
        };
        Ok(self.ctx.store.read(read).await?)
    }
}

/// An edit to the text alone reaches the app a day after it read the page, and makes the score old.
async fn finds_an_edit_under_the_same_title(board: Recorded) -> Outcome {
    let page = fixture(board.page.1)?;
    assert!(page.contains(board.words));
    let boards = Boards::default();
    boards.set(board.list.0, Page::Text(fixture(board.list.1)?));
    boards.set(board.page.0, Page::Text(page.clone()));
    let (app, _fake) = scored_on(boards, board.followed, board.words).await?;
    let before = only_job(&app).await?;
    assert_eq!(app.reads_of(board.page.0), 1);

    app.seam.move_wall(DAY - 1);
    app.report().await?;
    assert_eq!(app.reads_of(board.page.0), 1, "it read the page today");
    app.seam.move_wall(1);
    let same = app.report().await?;
    assert_eq!(app.reads_of(board.page.0), 2);
    assert_eq!(
        (&same["inserted"], &same["seen_again"]),
        (&json!(0), &same["fetched"])
    );
    let unchanged = only_job(&app).await?;
    let fields = before.as_object().ok_or("no job")?;
    let changed: Vec<_> = fields
        .iter()
        .filter(|(name, value)| unchanged[name.as_str()] != **value)
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(changed, ["last_seen_at"], "the text is the same");

    let edited = page.replace(board.words, &format!("{NEW_WORDS} {}", board.words));
    app.boards.set(board.page.0, Page::Text(edited));
    app.seam.move_wall(DAY);
    app.report().await?;
    let after = only_job(&app).await?;
    assert_eq!(after["title"], before["title"]);
    let text = after["description"].as_str().unwrap_or_default();
    assert!(text.contains(NEW_WORDS), "{text}");
    assert_eq!(after["fit"]["score"], 80);
    assert_eq!(after["fit"]["out_of_date"], "posting");
    Ok(())
}

#[tokio::test]
async fn an_edit_of_the_text_alone_is_found_on_bamboohr() -> Outcome {
    finds_an_edit_under_the_same_title(BAMBOOHR).await
}

#[tokio::test]
async fn an_edit_of_the_text_alone_is_found_on_breezy() -> Outcome {
    finds_an_edit_under_the_same_title(BREEZY).await
}

#[tokio::test]
async fn an_edit_of_the_text_alone_is_found_on_smartrecruiters() -> Outcome {
    finds_an_edit_under_the_same_title(SMARTRECRUITERS).await
}

#[tokio::test]
async fn an_edit_of_the_text_alone_is_found_on_workday() -> Outcome {
    finds_an_edit_under_the_same_title(WORKDAY).await
}

pub fn page_of(id: u32) -> String {
    format!("acme.bamboohr.com/careers/{id}/detail")
}

pub fn bamboo(boards: &Boards, ids: impl Iterator<Item = u32>) {
    let whole = json!({ "result": { "jobOpening": { "description": DUTIES } } }).to_string();
    let listed: Vec<Value> = ids
        .map(|id| {
            boards.set(&page_of(id), Page::Text(whole.clone()));
            json!({ "id": id.to_string(), "jobOpeningName": format!("Engineer {id}") })
        })
        .collect();
    let list = json!({ "result": listed }).to_string();
    boards.set(BAMBOO_API, Page::Text(list));
}

fn counts(report: &Value) -> [&Value; 4] {
    ["inserted", "seen_again", "waiting", "closed"].map(|name| &report[name])
}

/// 1 scan reads at most 100 pages a board. New jobs come first, then the pages read longest ago.
#[tokio::test]
async fn r5_3_new_jobs_come_before_the_pages_to_read_again_and_100_is_the_most_of_both() -> Outcome
{
    let boards = Boards::default();
    bamboo(&boards, 1..=130);
    let app = App::open(boards).await?;
    app.follow(&[BAMBOO]).await?;
    let read = |app: &App| {
        let paths = app.server.paths();
        paths
            .iter()
            .filter(|path| path.ends_with("/detail"))
            .count()
    };
    assert_eq!(counts(&app.report().await?), [100, 0, 30, 0]);
    let listed = app.titles(json!({ "limit": 200 })).await?;
    assert_eq!(listed.len(), 130, "the list has the 30 that wait too");
    app.seam.move_wall(1);
    assert_eq!(counts(&app.report().await?), [0, 130, 0, 0]);
    assert_eq!(read(&app), 130);

    bamboo(&app.boards, 1..=131);
    app.seam.move_wall(DAY);
    assert_eq!(counts(&app.report().await?), [1, 130, 0, 0]);
    assert_eq!(read(&app), 230);
    assert_eq!(app.reads_of(&page_of(131)), 1);
    let again: usize = (1..=100).map(|id| app.reads_of(&page_of(id)) - 1).sum();
    assert_eq!(again, 99, "the pages of the first scan are the oldest");
    assert_eq!(counts(&app.report().await?), [0, 131, 0, 0]);
    assert_eq!(read(&app), 261);
    app.report().await?;
    assert_eq!(read(&app), 261, "each page is read once a day");
    Ok(())
}

/// The count in the progress is the count of the list, with the jobs past the 100th page.
#[tokio::test]
async fn the_live_count_holds_the_jobs_whose_pages_wait_for_a_later_scan() -> Outcome {
    let boards = Boards::default();
    bamboo(&boards, 1..=103);
    let app = App::open(boards).await?;
    app.follow(&[BAMBOO]).await?;
    let events = app.scan().await?;
    let notes: Vec<_> = events
        .iter()
        .filter_map(|event| event["progress_note"].as_str())
        .collect();
    assert_eq!(notes.last(), Some(&"1/1/103"));
    Ok(())
}

/// BambooHR lists 101 jobs and its first page takes a while. Meanwhile Greenhouse lists the 101st at the same link.
#[tokio::test]
async fn a_job_past_the_100th_page_that_another_board_adds_meanwhile_counts_1_time() -> Outcome {
    let boards = Boards::default();
    bamboo(&boards, 1..=101);
    let (page, list) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let text = json!({ "result": { "jobOpening": { "description": DUTIES } } }).to_string();
    boards.set(&page_of(1), Page::After(page.clone(), text));
    let mut job = greenhouse_job(101, "Engineer 101", "Pune, India", "2026-12-20T09:00:00Z");
    job["absolute_url"] = json!("https://acme.bamboohr.com/careers/101");
    let listed = json!({ "jobs": [job] }).to_string();
    boards.set(GREENHOUSE_API, Page::After(list.clone(), listed));
    let app = App::open(boards).await?;
    app.follow(&[BAMBOO, GREENHOUSE]).await?;
    let in_order = async {
        let mut seen = app.server.seen.subscribe();
        while app.reads_of(&page_of(1)) == 0 {
            seen.changed().await?;
        }
        let mut events = app.ctx.events.subscribe();
        list.notify_one();
        while app.titles(json!({})).await?.is_empty() {
            events.recv().await?;
        }
        page.notify_one();
        Ok::<_, Box<dyn Error>>(())
    };
    let (events, in_order) = tokio::join!(app.scan(), in_order);
    in_order?;
    let events = events?;
    assert_eq!(app.titles(json!({ "limit": 200 })).await?.len(), 101);
    let mut notes = events
        .iter()
        .filter_map(|event| event["progress_note"].as_str());
    assert_eq!(notes.next_back(), Some("2/2/101"));
    let reports = app.reports_of(&events).await?;
    let mut reports = reports.as_array().into_iter().flatten();
    let bamboo = reports.find(|board| board["source"] == "bamboohr");
    assert_eq!(
        counts(bamboo.ok_or("no report of BambooHR")?),
        [100, 1, 0, 0]
    );
    Ok(())
}

/// The app keeps the text it has of a job whose page it can't read.
#[tokio::test]
async fn a_page_that_breaks_or_a_board_that_goes_silent_loses_no_job() -> Outcome {
    let boards = Boards::default();
    bamboo(&boards, 1..=2);
    let app = App::open(boards).await?;
    app.follow(&[BAMBOO]).await?;
    app.report().await?;
    let kept = app.titles(json!({})).await?;

    app.boards.set(&page_of(1), Page::Text("{".to_owned()));
    app.seam.move_wall(DAY);
    let broken = app.report().await?;
    assert_eq!(counts(&broken), [0, 2, 0, 0]);
    assert_eq!(broken["dropped"], json!([]), "the app has the job");
    app.report().await?;
    assert_eq!(
        app.reads_of(&page_of(1)),
        2,
        "a broken page waits a day too"
    );

    app.boards.set(&page_of(1), Page::Status(429));
    app.boards.set(&page_of(2), Page::Status(429));
    app.seam.move_wall(DAY);
    let silent = app.report_of(&app.scan_as_time_passes().await?).await?;
    assert_eq!(counts(&silent), [0, 2, 0, 0]);
    assert_ne!(silent["failure"], Value::Null);
    assert_eq!(app.titles(json!({})).await?, kept);
    Ok(())
}

/// Nobody reads a job in the trash, so its page is left alone.
#[tokio::test]
async fn the_page_of_a_job_in_the_trash_is_not_read_again() -> Outcome {
    let boards = Boards::default();
    bamboo(&boards, 1..=1);
    let app = App::open(boards).await?;
    app.follow(&[BAMBOO]).await?;
    app.report().await?;
    let id = app.jobs(json!({})).await?[0]["id"].clone();
    app.call("jobs.trash", json!({ "id": id })).await?;
    app.seam.move_wall(DAY);
    assert_eq!(counts(&app.report().await?), [0, 1, 0, 0]);
    assert_eq!(app.reads_of(&page_of(1)), 1);
    Ok(())
}
