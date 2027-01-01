//! What a scan does with a board that fails: when it tries again, what it keeps, what it closes, and
//! what it says of the boards it did not read.

use super::pages::{bamboo, page_of};
use super::*;

const BAMBOOHR: &str = "https://acme.bamboohr.com";
const PUBLISHED: &str = "2026-12-20T00:00:00Z";
const SMART: &str = "https://jobs.smartrecruiters.com/acme";
const SMART_FIRST: &str = "api.smartrecruiters.com/v1/companies/acme/postings?limit=100&offset=0";
const SMART_SECOND: &str =
    "api.smartrecruiters.com/v1/companies/acme/postings?limit=100&offset=100";
const LEVER_PAGE: &str = "jobs.lever.co/acme";

fn job(number: u32, title: &str) -> Value {
    greenhouse_job(number, title, "Pune", PUBLISHED)
}

fn listed(jobs: &[Value]) -> Page {
    Page::Text(json!({ "jobs": jobs }).to_string())
}

fn greenhouse(number: usize) -> (String, String) {
    (
        format!("https://boards.greenhouse.io/acme{number}"),
        format!("boards-api.greenhouse.io/v1/boards/acme{number}/jobs?content=true"),
    )
}

/// The app with some boards followed, where an answer may take 2 s.
async fn following(boards: Boards, urls: &[&str]) -> Result<App, Box<dyn Error>> {
    let server = boards.serve().await?;
    let network = Network {
        timeout: Duration::from_secs(2),
        ..server.network()
    };
    let app = App::on_network(TempDir::new()?, boards, server, network, NOW).await?;
    keep_boards(&app.ctx, &[]).await?;
    app.follow(urls).await?;
    Ok(app)
}

impl App {
    fn asked(&self, page: &str) -> usize {
        let seen = self.server.seen().into_iter();
        seen.filter(|request| format!("{}{}", request.host, request.path) == page)
            .count()
    }

    /// The link and the reason of each board that the last scan did not read whole.
    pub async fn unread(&self) -> Result<Vec<(String, String)>, Box<dyn Error>> {
        let last_scan = &self.call("sources.list", json!({})).await?["last_scan"];
        let unread = last_scan["unread"].as_array().ok_or("no list")?.iter();
        let words = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        Ok(unread
            .map(|board| (words(&board["url"]), words(&board["failure"])))
            .collect())
    }

    async fn open_titles(&self) -> Result<BTreeSet<String>, Box<dyn Error>> {
        Ok(self.titles(json!({})).await?.into_iter().collect())
    }
}

fn set_of(titles: &[&str]) -> BTreeSet<String> {
    titles.iter().map(|title| (*title).to_owned()).collect()
}

fn because(url: &str, code: &str) -> Vec<(String, String)> {
    vec![(url.to_owned(), code.to_owned())]
}

async fn waits_out(asked: Option<&'static str>, pause: Duration) -> Outcome {
    let boards = Boards::default();
    let turns = vec![Page::SlowDown(asked), listed(&[job(1, "Engineer")])];
    boards.set(GREENHOUSE_API, Page::InTurn(turns));
    let app = following(boards, &[GREENHOUSE]).await?;
    assert_eq!(
        last(&app.scan_as_time_passes().await?, "state"),
        "succeeded"
    );
    assert_eq!(app.unread().await?, []);
    assert_eq!(app.titles(json!({})).await?, ["Engineer"]);
    assert_eq!(app.asked(GREENHOUSE_API), 2);
    let waited = Duration::from_millis(app.ctx.clock.running().try_into()?);
    assert!(waited >= pause, "{waited:?}");
    Ok(())
}

#[tokio::test]
async fn a_board_that_says_slow_down_is_read_after_the_pause_it_asked_for() -> Outcome {
    waits_out(Some("120"), Duration::from_mins(2)).await
}

#[tokio::test]
async fn a_board_that_says_slow_down_and_not_for_how_long_is_read_after_a_minute() -> Outcome {
    waits_out(None, Duration::from_mins(1)).await
}

#[tokio::test]
async fn while_1_host_rests_the_other_hosts_are_read_and_then_all_of_its_boards() -> Outcome {
    let boards = Boards::default();
    let mut links = Vec::new();
    for number in 0..40 {
        let (link, api) = greenhouse(number);
        let mut found = job(number as u32, "Engineer");
        found["company_name"] = json!("Green");
        let page = listed(&[found]);
        let page = match number {
            0 | 20 => Page::InTurn(vec![Page::SlowDown(Some("60")), page]),
            _ => page,
        };
        boards.set(&api, page);
        links.push(link);
    }
    for number in 0..10 {
        let slug = format!("lever{number}");
        let mut found = lever_job("a", "Engineer", "Pune", NOW - DAY);
        found["hostedUrl"] = json!(format!("https://jobs.lever.co/{slug}/a"));
        let api = format!("api.lever.co/v0/postings/{slug}?mode=json");
        boards.set(&api, Page::Text(json!([found]).to_string()));
        boards.set(&format!("jobs.lever.co/{slug}"), Page::Text(String::new()));
        links.push(format!("https://jobs.lever.co/{slug}"));
    }
    let links: Vec<&str> = links.iter().map(String::as_str).collect();
    let app = following(boards, &links).await?;
    let mut events = app.ctx.events.subscribe();
    let asked = app.call("scan.run", json!({})).await?;
    let others_are_read = async {
        loop {
            events.recv().await?;
            let jobs = app.jobs(json!({ "search": "lever" })).await?;
            if jobs.len() == 10 {
                return Ok::<_, Box<dyn Error>>(());
            }
        }
    };
    let limit = Deadline::lasting(Duration::from_secs(15));
    Clock::start(0).within(limit, others_are_read).await??;
    let first = greenhouse(0).1;
    assert_eq!(app.asked(&first), 1, "its host rests");

    let events = tokio::select! {
        events = ended(&mut events, &asked["id"]) => events?,
        () = app.time_passes() => Vec::new(),
    };
    assert_eq!(last(&events, "state"), "succeeded");
    assert_eq!(app.unread().await?, []);
    assert_eq!(app.jobs(json!({})).await?.len(), 50);
    assert_eq!(app.asked(&first), 2);
    let paths = app.server.paths().into_iter();
    assert_eq!(paths.filter(|path| path.contains("/boards/")).count(), 42);
    Ok(())
}

#[tokio::test]
async fn a_host_that_goes_on_saying_slow_down_gets_1_more_try_a_board() -> Outcome {
    let boards = Boards::default();
    boards.set(GREENHOUSE_API, Page::SlowDown(Some("60")));
    boards.list(LEVER_API, &[lever_job("a", "Engineer", "Pune", NOW - DAY)]);
    let app = following(boards, &[GREENHOUSE, LEVER]).await?;
    assert_eq!(
        last(&app.scan_as_time_passes().await?, "state"),
        "succeeded"
    );
    assert_eq!(app.unread().await?, because(GREENHOUSE, "board_busy"));
    assert_eq!(app.asked(GREENHOUSE_API), 2);
    assert_eq!(app.titles(json!({})).await?, ["Engineer"]);
    Ok(())
}

/// 8 boards at once ask a host that wants 200 s after each answer, and nobody waits a third time.
#[tokio::test]
async fn a_scan_gives_up_on_a_host_whose_pauses_add_up_to_more_than_5_minutes() -> Outcome {
    let boards = Boards::default();
    let mut links = vec![LEVER.to_owned()];
    boards.list(LEVER_API, &[]);
    for number in 0..40 {
        let (link, api) = greenhouse(number);
        boards.set(&api, Page::SlowDown(Some("200")));
        links.push(link);
    }
    let links: Vec<&str> = links.iter().map(String::as_str).collect();
    let app = following(boards, &links).await?;
    assert_eq!(
        last(&app.scan_as_time_passes().await?, "state"),
        "succeeded"
    );
    assert_eq!(app.unread().await?.len(), 40);
    let paths = app.server.paths().into_iter();
    let asked = paths.filter(|path| path.contains("/boards/")).count();
    assert!(asked <= 16, "{asked} requests");
    Ok(())
}

#[tokio::test]
async fn a_scan_does_not_wait_for_a_host_that_asks_for_more_than_5_minutes() -> Outcome {
    let boards = Boards::default();
    boards.set(GREENHOUSE_API, Page::SlowDown(Some("301")));
    let (other, other_api) = greenhouse(1);
    boards.set(&other_api, listed(&[job(1, "Engineer")]));
    boards.list(LEVER_API, &[]);
    let app = following(boards, &[LEVER, GREENHOUSE]).await?;
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.unread().await?, because(GREENHOUSE, "board_busy"));
    app.follow(&[&other]).await?;
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.unread().await?.len(), 2, "the host still rests");
    assert_eq!((app.asked(GREENHOUSE_API), app.asked(&other_api)), (1, 0));
    Ok(())
}

#[tokio::test]
async fn a_board_that_answers_too_late_is_read_on_its_second_try() -> Outcome {
    let boards = Boards::default();
    let turns = vec![Page::Never, listed(&[job(1, "Engineer")])];
    boards.set(GREENHOUSE_API, Page::InTurn(turns));
    let app = following(boards, &[GREENHOUSE]).await?;
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.unread().await?, []);
    assert_eq!(app.titles(json!({})).await?, ["Engineer"]);
    assert_eq!(app.asked(GREENHOUSE_API), 2);
    Ok(())
}

#[tokio::test]
async fn a_board_whose_reply_breaks_off_is_read_on_its_second_try() -> Outcome {
    let boards = Boards::default();
    let broken = Page::Text("{\"jobs\": [{\"title\": ".to_owned());
    let turns = vec![broken, listed(&[job(1, "Engineer")])];
    boards.set(GREENHOUSE_API, Page::InTurn(turns));
    let app = following(boards, &[GREENHOUSE]).await?;
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.unread().await?, []);
    assert_eq!(app.titles(json!({})).await?, ["Engineer"]);
    assert_eq!(app.asked(GREENHOUSE_API), 2);
    Ok(())
}

#[tokio::test]
async fn a_scan_that_no_board_answers_in_time_ends_as_no_network_after_its_first_boards() -> Outcome
{
    let boards = Boards::default();
    let mut links = Vec::new();
    for number in 0..40 {
        let (link, api) = greenhouse(number);
        boards.set(&api, Page::Never);
        links.push(link);
    }
    let links: Vec<&str> = links.iter().map(String::as_str).collect();
    let app = following(boards, &links).await?;
    let events = app.scan().await?;
    assert_eq!(last(&events, "error_code"), "network");
    let asked = app.server.paths().len();
    assert!(asked < 40, "{asked} requests for 40 boards");
    Ok(())
}

#[tokio::test]
async fn a_board_that_answers_too_late_2_times_is_named_as_timed_out_and_not_asked_again() -> Outcome
{
    let boards = Boards::default();
    boards.set(GREENHOUSE_API, Page::Never);
    boards.list(LEVER_API, &[]);
    let app = following(boards, &[GREENHOUSE, LEVER]).await?;
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.unread().await?, because(GREENHOUSE, "board_timed_out"));
    assert_eq!(app.asked(GREENHOUSE_API), 2);
    assert_eq!(app.asked(LEVER_API), 1);
    Ok(())
}

#[tokio::test]
async fn the_second_try_of_a_board_comes_after_the_first_try_of_every_other_board() -> Outcome {
    let boards = Boards::default();
    let mut links = Vec::new();
    for number in 0..20 {
        let (link, api) = greenhouse(number);
        let page = match number {
            0 => Page::InTurn(vec![Page::Status(500), listed(&[])]),
            _ => listed(&[]),
        };
        boards.set(&api, page);
        links.push(link);
    }
    let app = following(
        boards,
        &links.iter().map(String::as_str).collect::<Vec<_>>(),
    )
    .await?;
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    let asked = app.server.paths();
    assert_eq!(asked.len(), 21);
    assert!(asked[14..].iter().any(|path| path.contains("/acme0/")));
    Ok(())
}

#[tokio::test]
async fn a_board_that_is_gone_or_refuses_the_app_says_so() -> Outcome {
    for (status, code, asked) in [
        (404, "board_closed", 1),
        (403, "board_refused", 2),
        (401, "board_refused", 2),
        (500, "board_unreadable", 2),
    ] {
        let boards = Boards::default();
        boards.set(GREENHOUSE_API, Page::Status(status));
        let app = following(boards, &[GREENHOUSE]).await?;
        assert_eq!(last(&app.scan().await?, "state"), "succeeded", "{status}");
        assert_eq!(app.unread().await?, because(GREENHOUSE, code), "{status}");
        assert_eq!(app.asked(GREENHOUSE_API), asked, "{status}");
    }
    Ok(())
}

#[tokio::test]
async fn a_job_the_app_can_t_read_does_not_keep_the_others_open() -> Outcome {
    let boards = Boards::default();
    let unreadable = json!({ "title": "Broken" });
    boards.list(
        GREENHOUSE_API,
        &[
            job(1, "Stays"),
            job(2, "Goes"),
            job(3, "R&amp;D breaks"),
            job(4, "Loses its title"),
        ],
    );
    let app = following(boards, &[GREENHOUSE]).await?;
    app.scan().await?;
    let mut breaks = job(3, "R&amp;D breaks");
    breaks["location"] = json!("Pune");
    let mut nameless = job(4, "");
    nameless["title"] = Value::Null;
    app.boards.list(
        GREENHOUSE_API,
        &[job(1, "Stays"), breaks, nameless, unreadable],
    );
    app.seam.move_wall(1);
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    assert_eq!(
        app.open_titles().await?,
        set_of(&["Stays", "R&D breaks", "Loses its title"]),
        "the board still lists the 2 jobs it broke"
    );
    assert_eq!(app.titles(json!({ "tab": "closed" })).await?, ["Goes"]);
    Ok(())
}

#[tokio::test]
async fn a_board_whose_every_job_is_unreadable_is_not_read_and_closes_nothing() -> Outcome {
    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &[job(1, "Engineer"), job(2, "Designer")]);
    let app = following(boards, &[GREENHOUSE]).await?;
    app.scan().await?;
    let renamed = |number, title| {
        let mut job = job(number, title);
        job["name"] = job["title"].take();
        job
    };
    let all = [renamed(1, "Engineer"), renamed(3, "Writer")];
    app.boards.list(GREENHOUSE_API, &all);
    app.seam.move_wall(1);
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.unread().await?, because(GREENHOUSE, "board_unreadable"));
    let last_scan = &app.call("sources.list", json!({})).await?["last_scan"];
    assert_eq!(last_scan["read_none"], true);
    assert_eq!(app.open_titles().await?, set_of(&["Designer", "Engineer"]));
    assert_eq!(
        app.asked(GREENHOUSE_API),
        2,
        "the same answer is not asked again"
    );
    Ok(())
}

#[tokio::test]
async fn a_company_page_that_fails_2_times_costs_no_job_and_is_named() -> Outcome {
    for page in [Page::Status(500), Page::Never] {
        let boards = Boards::default();
        boards.list(LEVER_API, &[lever_job("a", "Engineer", "Pune", NOW - DAY)]);
        boards.set(LEVER_PAGE, page);
        let app = following(boards, &[LEVER]).await?;
        assert_eq!(last(&app.scan().await?, "state"), "succeeded");
        assert_eq!(app.titles(json!({})).await?, ["Engineer"]);
        assert_eq!(app.unread().await?.len(), 1);
        assert_eq!((app.asked(LEVER_API), app.asked(LEVER_PAGE)), (1, 2));

        let title = Page::Text("<title>Acme Rockets</title>".to_owned());
        app.boards.set(LEVER_PAGE, title);
        app.seam.move_wall(1);
        app.scan().await?;
        assert_eq!(app.jobs(json!({})).await?[0]["company"], "Acme Rockets");

        app.boards.list(LEVER_API, &[]);
        app.boards.set(LEVER_PAGE, Page::Status(500));
        app.seam.move_wall(1);
        app.scan().await?;
        assert_eq!(app.titles(json!({ "tab": "closed" })).await?, ["Engineer"]);
    }
    Ok(())
}

#[tokio::test]
async fn a_company_page_that_works_on_its_second_try_names_the_company_at_once() -> Outcome {
    let boards = Boards::default();
    boards.list(LEVER_API, &[lever_job("a", "Engineer", "Pune", NOW - DAY)]);
    let title = Page::Text("<title>Acme Rockets</title>".to_owned());
    let turns = vec![Page::SlowDown(Some("60")), title];
    boards.set(LEVER_PAGE, Page::InTurn(turns));
    let app = following(boards, &[LEVER]).await?;
    assert_eq!(
        last(&app.scan_as_time_passes().await?, "state"),
        "succeeded"
    );
    assert_eq!(app.unread().await?, []);
    assert_eq!(app.jobs(json!({})).await?[0]["company"], "Acme Rockets");
    assert_eq!(app.asked(LEVER_API), 1, "the list was read once");
    Ok(())
}

fn smart_page(numbers: std::ops::Range<u32>, total: u32) -> Page {
    let content: Vec<Value> = numbers
        .map(|number| {
            let whole =
                json!({ "jobAd": { "sections": { "jobDescription": { "text": DUTIES } } } });
            json!({ "id": number.to_string(), "name": format!("Engineer {number}"), "ad": whole })
        })
        .collect();
    Page::Text(json!({ "totalFound": total, "content": content }).to_string())
}

/// A board of `total` jobs on 2 pages, each with a page of its own for its text.
fn smart(boards: &Boards, total: u32) {
    boards.set(SMART_FIRST, smart_page(0..100.min(total), total));
    boards.set(SMART_SECOND, smart_page(100..total, total));
    let text = json!({ "jobAd": { "sections": { "jobDescription": { "text": DUTIES } } } });
    for number in 0..total {
        let page = format!("api.smartrecruiters.com/v1/companies/acme/postings/{number}");
        boards.set(&page, Page::Text(text.to_string()));
    }
}

#[tokio::test]
async fn a_list_read_in_part_closes_no_job_and_the_next_whole_one_does() -> Outcome {
    let boards = Boards::default();
    smart(&boards, 101);
    let app = following(boards, &[SMART]).await?;
    app.scan().await?;
    app.seam.move_wall(1);
    app.scan().await?;
    let counts =
        async || Ok::<_, Box<dyn Error>>(app.call("jobs.list", json!({})).await?["counts"].clone());
    assert_eq!(counts().await?["all"], 101);

    app.boards.set(SMART_SECOND, Page::Status(500));
    app.seam.move_wall(1);
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.unread().await?, because(SMART, "board_unreadable"));
    assert_eq!(counts().await?["closed"], 0);

    smart(&app.boards, 100);
    app.seam.move_wall(1);
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    assert_eq!(
        (&counts().await?["all"], &counts().await?["closed"]),
        (&json!(100), &json!(1))
    );
    Ok(())
}

#[tokio::test]
async fn a_list_that_stops_goes_on_from_the_page_where_it_stopped() -> Outcome {
    let boards = Boards::default();
    smart(&boards, 101);
    let turns = vec![Page::SlowDown(Some("60")), smart_page(100..101, 101)];
    boards.set(SMART_SECOND, Page::InTurn(turns));
    let app = following(boards, &[SMART]).await?;
    assert_eq!(
        last(&app.scan_as_time_passes().await?, "state"),
        "succeeded"
    );
    assert_eq!(app.unread().await?, []);
    assert_eq!((app.asked(SMART_FIRST), app.asked(SMART_SECOND)), (1, 2));
    Ok(())
}

#[tokio::test]
async fn the_pages_of_the_jobs_go_on_after_a_pause_and_100_stays_the_most() -> Outcome {
    let boards = Boards::default();
    smart(&boards, 101);
    let slow = "api.smartrecruiters.com/v1/companies/acme/postings/50";
    let text = json!({ "jobAd": { "sections": { "jobDescription": { "text": DUTIES } } } });
    let turns = vec![Page::SlowDown(Some("60")), Page::Text(text.to_string())];
    boards.set(slow, Page::InTurn(turns));
    let app = following(boards, &[SMART]).await?;
    assert_eq!(
        last(&app.scan_as_time_passes().await?, "state"),
        "succeeded"
    );
    assert_eq!(app.unread().await?, []);
    let paths = app.server.paths().into_iter();
    let pages = paths.filter(|path| !path.contains('?')).count();
    assert_eq!(pages, 101, "1 of them gave no page");
    assert_eq!(app.asked(slow), 2);
    let jobs = app.jobs(json!({ "limit": 200 })).await?;
    assert_eq!(jobs.len(), 101, "a later scan reads the page of the last 1");
    Ok(())
}

/// The jobs whose pages a scan of 3 jobs asked for, and those that got their text, when these pages answer in this way.
async fn read_with(pages: Vec<(u32, Page)>) -> Result<(Vec<String>, Vec<String>), Box<dyn Error>> {
    let boards = Boards::default();
    bamboo(&boards, 1..=3);
    for (id, page) in pages {
        boards.set(&page_of(id), page);
    }
    let app = following(boards, &[BAMBOOHR]).await?;
    assert_eq!(
        last(&app.scan_as_time_passes().await?, "state"),
        "succeeded"
    );
    let mut with_text = Vec::new();
    for job in app.jobs(json!({})).await? {
        let job = app.call("jobs.get", json!({ "id": job["id"] })).await?;
        if job["description"] != "" {
            with_text.push(job["title"].as_str().ok_or("no title")?.to_owned());
        }
    }
    with_text.sort();
    let mut asked = app.server.paths();
    asked.retain(|path| path.ends_with("/detail"));
    Ok((asked, with_text))
}

fn pages_of(ids: &[u32]) -> Vec<String> {
    let path = |id| format!("/careers/{id}/detail");
    ids.iter().map(path).collect()
}

#[tokio::test]
async fn a_job_whose_page_never_answers_takes_no_text_from_the_jobs_after_it() -> Outcome {
    let (asked, with_text) = read_with(vec![(1, Page::Never)]).await?;
    assert_eq!(asked, pages_of(&[1, 2, 3, 1]));
    assert_eq!(with_text, ["Engineer 2", "Engineer 3"]);
    Ok(())
}

#[tokio::test]
async fn a_scan_leaves_a_board_after_2_jobs_whose_pages_never_answer() -> Outcome {
    let (asked, with_text) = read_with(vec![(1, Page::Never), (2, Page::Never)]).await?;
    assert_eq!(asked, pages_of(&[1, 2]));
    assert_eq!(with_text, Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn a_board_whose_only_job_never_answers_is_asked_for_it_2_times() -> Outcome {
    let boards = Boards::default();
    bamboo(&boards, 1..=1);
    boards.set(&page_of(1), Page::Never);
    let app = following(boards, &[BAMBOOHR]).await?;
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.unread().await?, because(BAMBOOHR, "board_timed_out"));
    assert_eq!(app.asked(&page_of(1)), 2);
    assert_eq!(app.titles(json!({})).await?, ["Engineer 1"]);
    Ok(())
}

#[tokio::test]
async fn a_board_that_says_slow_down_goes_on_with_the_same_job() -> Outcome {
    let whole = json!({ "result": { "jobOpening": { "description": DUTIES } } }).to_string();
    let turns = vec![Page::SlowDown(Some("60")), Page::Text(whole)];
    let (asked, with_text) = read_with(vec![(1, Page::InTurn(turns))]).await?;
    assert_eq!(asked, pages_of(&[1, 1, 2, 3]));
    assert_eq!(with_text, ["Engineer 1", "Engineer 2", "Engineer 3"]);
    Ok(())
}
