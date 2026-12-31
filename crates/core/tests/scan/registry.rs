//! The boards the app ships with, which a scan reads beside the followed ones.

use std::collections::{BTreeSet, HashSet};

use findsyoujobs_sources::board::{Board, lists_newest};
use findsyoujobs_store::{Connection, FILE_NAME, MIGRATIONS, sources};

use super::*;

const DATABRICKS: &str = "https://boards.greenhouse.io/databricks";
const DATABRICKS_API: &str = "boards-api.greenhouse.io/v1/boards/databricks/jobs?content=true";
const STRIPE: &str = "https://boards.greenhouse.io/stripe";
const STRIPE_API: &str = "boards-api.greenhouse.io/v1/boards/stripe/jobs?content=true";
const PALANTIR: &str = "https://jobs.lever.co/palantir";
const PALANTIR_API: &str = "api.lever.co/v0/postings/palantir?mode=json";
const MEESHO: &str = "https://jobs.lever.co/meesho";
const MEESHO_API: &str = "api.lever.co/v0/postings/meesho?mode=json";
const PUBLISHED: &str = "2026-12-20T00:00:00Z";
/// The migrations before the one that brings the registry.
const BEFORE: &[&str] = MIGRATIONS.split_at(17).0;

fn board_of(slug: &str, jobs: &[&str]) -> Page {
    let jobs: Vec<Value> = jobs
        .iter()
        .enumerate()
        .map(|(number, title)| {
            let mut job = greenhouse_job(number as u32, title, "Pune", PUBLISHED);
            job["absolute_url"] =
                json!(format!("https://boards.greenhouse.io/{slug}/jobs/{number}"));
            job["company_name"] = json!(format!("{slug} careers"));
            job
        })
        .collect();
    Page::Text(json!({ "jobs": jobs }).to_string())
}

impl App {
    async fn companies(&self) -> Result<BTreeSet<String>, Box<dyn Error>> {
        let jobs = self.jobs(json!({})).await?;
        let companies = jobs.iter().filter_map(|job| job["company"].as_str());
        Ok(companies.map(str::to_owned).collect())
    }

    async fn last_scan(&self) -> Result<Value, Box<dyn Error>> {
        Ok(self.call("sources.list", json!({})).await?["last_scan"].clone())
    }
}

#[test]
fn the_app_ships_at_least_300_boards_of_at_least_5_kinds_and_can_read_each_one() -> Outcome {
    let folder = TempDir::new()?;
    Store::open(folder.path())?.close()?;
    let db = Connection::open(folder.path().join(FILE_NAME))?;
    assert_eq!(sources::followed(&db)?, []);
    let boards = sources::enabled(&db)?;
    assert!(boards.len() >= 300, "{} boards", boards.len());
    let mut kinds = HashSet::new();
    for shipped in boards {
        let board = Board::find(&shipped.url)?;
        assert_eq!(board.url, shipped.url);
        assert_eq!(board.source.name, shipped.source, "{}", shipped.url);
        kinds.insert(shipped.source.clone());
        if lists_newest(&shipped.source) {
            assert_eq!(shipped.company, None, "{}", shipped.url);
            continue;
        }
        let company = shipped.company.unwrap_or_default();
        assert_eq!(company.trim(), company, "{}", shipped.url);
        assert!(
            company.chars().any(char::is_alphanumeric),
            "{}",
            shipped.url
        );
        assert!(!company.contains(".co/"), "{company}");
    }
    assert!(kinds.len() >= 5, "{kinds:?}");
    for open in [
        "remoteok",
        "remotive",
        "arbeitnow",
        "hackernews",
        "weworkremotely",
    ] {
        assert!(kinds.contains(open), "{open} is not in {kinds:?}");
    }
    Ok(())
}

#[tokio::test]
async fn with_no_company_followed_a_scan_finds_jobs_under_the_names_of_their_companies() -> Outcome
{
    let boards = Boards::default();
    boards.set(
        DATABRICKS_API,
        board_of("databricks", &["Engineer", "Designer"]),
    );
    boards.set(
        MEESHO_API,
        Page::Text(json!([lever_job("a", "Engineer", "Pune", NOW - DAY)]).to_string()),
    );
    let app = App::with_registry(boards, &[DATABRICKS, MEESHO]).await?;
    assert_eq!(app.followed().await?, Vec::<Value>::new());
    let events = app.scan().await?;
    assert_eq!(last(&events, "state"), "succeeded");
    assert_eq!(app.jobs(json!({})).await?.len(), 3);
    let named = ["Databricks", "Meesho"].map(str::to_owned);
    assert_eq!(app.companies().await?, BTreeSet::from(named));
    assert_eq!(app.followed().await?, Vec::<Value>::new());
    let notes: Vec<_> = events
        .iter()
        .filter_map(|event| event["progress_note"].as_str())
        .collect();
    assert_eq!(
        (notes.first(), notes.last()),
        (Some(&"0/2/0"), Some(&"2/2/3"))
    );
    Ok(())
}

#[tokio::test]
async fn a_shipped_board_the_user_follows_and_then_unfollows_is_still_read() -> Outcome {
    let boards = Boards::default();
    boards.set(DATABRICKS_API, board_of("databricks", &["Engineer"]));
    let app = App::with_registry(boards, &[DATABRICKS]).await?;
    app.follow(&[DATABRICKS]).await?;
    let followed = app.followed().await?;
    assert_eq!(followed.len(), 1);
    assert_eq!(followed[0]["company"], "Databricks", "no scan has run");
    app.call("sources.unfollow", json!({ "url": DATABRICKS }))
        .await?;
    assert_eq!(app.followed().await?, Vec::<Value>::new());
    app.scan().await?;
    assert_eq!(app.titles(json!({})).await?, ["Engineer"]);
    Ok(())
}

#[tokio::test]
async fn r5_19_a_company_is_followed_by_its_name_or_by_any_link_that_names_it() -> Outcome {
    const GITLAB: &str = "https://boards.greenhouse.io/gitlab";
    const SCALE: &str = "https://boards.greenhouse.io/scaleai";
    const DNB: &str = "https://jobs.lever.co/dnb";
    const HUGGING_FACE: &str = "https://apply.workable.com/huggingface";
    const DIGITAL_OCEAN: &str = "https://boards.greenhouse.io/digitalocean98";
    let shipped = [
        GITLAB,
        SCALE,
        DNB,
        HUGGING_FACE,
        DIGITAL_OCEAN,
        "https://capitalone.wd12.myworkdayjobs.com/Capital_One",
        "https://boards.greenhouse.io/databricks",
        "https://jobs.ashbyhq.com/openai",
        "https://jobs.ashbyhq.com/telus-digital",
    ];
    for (typed, url, company) in [
        ("gitlab", GITLAB, Some("GitLab")),
        ("  GitLab ", GITLAB, Some("GitLab")),
        ("GitLab Inc.", GITLAB, Some("GitLab")),
        ("https://about.gitlab.com/jobs/", GITLAB, Some("GitLab")),
        ("about.gitlab.com/jobs", GITLAB, Some("GitLab")),
        ("gitlab.com", GITLAB, Some("GitLab")),
        ("boards.greenhouse.io/gitlab", GITLAB, Some("GitLab")),
        (
            "https://job-boards.greenhouse.io/gitlab/jobs/8231",
            GITLAB,
            Some("GitLab"),
        ),
        ("scale", SCALE, Some("Scale AI")),
        ("Dun & Bradstreet", DNB, Some("Dun & Bradstreet")),
        (
            "https://huggingface.co/jobs",
            HUGGING_FACE,
            Some("Hugging Face"),
        ),
        (
            "https://www.huggingface.co.uk/",
            HUGGING_FACE,
            Some("Hugging Face"),
        ),
        ("digital ocean", DIGITAL_OCEAN, Some("DigitalOcean")),
        ("digitalocean98", DIGITAL_OCEAN, Some("DigitalOcean")),
        ("https://jobs.lever.co/acme/1234?source=x", LEVER, None),
        ("jobs.lever.co/acme", LEVER, None),
    ] {
        let app = App::with_registry(Boards::default(), &shipped).await?;
        let input = json!({ "company": typed });
        let followed = app.call("sources.follow", input.clone()).await?;
        assert_eq!(followed["url"], url, "{typed}");
        assert_eq!(followed["company"], json!(company), "{typed}");
        assert_eq!(followed["was_followed"], false, "{typed}");
        let again = app.call("sources.follow", input).await?;
        assert_eq!(again["was_followed"], true, "{typed}");
        assert_eq!(app.followed().await?.len(), 1, "{typed}");
    }
    let app = App::with_registry(Boards::default(), &shipped).await?;
    for typed in ["gitlab.com", "scale"] {
        let input = json!({ "company": typed });
        let followed = app.call("sources.follow", input).await?;
        assert_eq!(followed["was_followed"], false, "{typed}");
    }
    let app = App::with_registry(Boards::default(), &shipped).await?;
    for typed in [
        "",
        " ",
        "zzzz",
        "d",
        "open",
        "labgit",
        "example.com",
        "https://example.com/gitlab",
        "https://www.linkedin.com/company/gitlab",
    ] {
        let refused = app
            .call("sources.follow", json!({ "company": typed }))
            .await;
        let code = refused.map_err(|error| error.code());
        assert_eq!(code, Err(ErrorCode::BoardUnknown), "{typed}");
    }
    assert_eq!(app.followed().await?, Vec::<Value>::new());
    Ok(())
}

#[tokio::test]
async fn r5_10_a_title_that_no_job_has_is_named_with_the_titles_nearest_to_it() -> Outcome {
    let boards = Boards::default();
    let titles = ["Engineering Manager", "Backend Engineer", "Account Manager"];
    boards.set(DATABRICKS_API, board_of("databricks", &titles));
    let app = App::with_registry(boards, &[DATABRICKS]).await?;
    let berlin = json!({ "geonames_id": 2_950_159, "label": "Berlin", "kind": "city" });
    let empty = async |app: &App| -> Result<Value, Box<dyn Error>> {
        Ok(app.last_scan().await?["empty_titles"].clone())
    };
    let wanted = json!([
        "EM",
        "bakend enginer",
        "Backend Engineer",
        "Rust Backend Engineer",
        "Xyzzy"
    ]);
    app.call("prefs.save", json!({ "titles": wanted })).await?;
    app.scan().await?;
    let found = empty(&app).await?;
    let found = found.as_array().ok_or("no titles")?;
    let first = |at: usize| {
        (
            &found[at]["title"],
            &found[at]["postings"],
            &found[at]["nearest"][0],
        )
    };
    assert_eq!(found.len(), 4, "{found:?}");
    assert_eq!(
        first(0),
        (&json!("EM"), &json!(0), &json!("Engineering Manager"))
    );
    assert_eq!(first(1).0, "bakend enginer");
    assert_ne!(first(1).2, "Backend Engineer", "the user has that title");
    assert_eq!(
        found[3],
        json!({ "title": "Xyzzy", "postings": 0, "nearest": [] })
    );

    app.call(
        "prefs.save",
        json!({ "titles": ["bakend enginer", "Account Manager"] }),
    )
    .await?;
    app.scan().await?;
    assert_eq!(empty(&app).await?[0]["nearest"][0], "Backend Engineer");
    assert_eq!(empty(&app).await?[1], Value::Null);

    app.call(
        "prefs.save",
        json!({ "titles": ["Account Manager"], "places": [berlin] }),
    )
    .await?;
    app.scan().await?;
    assert_eq!(empty(&app).await?[0]["postings"], 1, "the job is in Pune");
    app.call("prefs.save", json!({ "titles": ["Designer"] }))
        .await?;
    assert_eq!(empty(&app).await?, json!([]), "the user dropped the title");
    Ok(())
}

#[test]
fn an_update_keeps_the_companies_the_user_follows_and_adds_the_shipped_boards() -> Outcome {
    let folder = TempDir::new()?;
    Store::open_with(folder.path(), BEFORE)?.close()?;
    let db = Connection::open(folder.path().join(FILE_NAME))?;
    let old = "INSERT INTO sources (id, url, source, origin, added_at) VALUES (?1, ?1, ?2, 'followed', ?3)";
    db.execute(old, (PALANTIR, "lever", 1))?;
    db.execute(old, (DATABRICKS, "greenhouse", 2))?;
    drop(db);
    Store::open(folder.path())?.close()?;
    let db = Connection::open(folder.path().join(FILE_NAME))?;
    let followed = |db: &_| -> Result<Vec<_>, Box<dyn Error>> {
        let followed = sources::followed(db)?.into_iter();
        Ok(followed.map(|board| (board.url, board.company)).collect())
    };
    let databricks = (DATABRICKS.to_owned(), Some("Databricks".to_owned()));
    assert_eq!(followed(&db)?, [(PALANTIR.to_owned(), None), databricks]);
    let read = |db: &_| -> Result<Vec<String>, Box<dyn Error>> {
        let boards = sources::enabled(db)?.into_iter();
        Ok(boards.map(|board| board.url).collect())
    };
    let before = read(&db)?;
    assert_eq!(
        before[..2],
        [PALANTIR, DATABRICKS],
        "the followed boards come first"
    );
    sources::unfollow(&db, PALANTIR)?;
    sources::unfollow(&db, DATABRICKS)?;
    let after = read(&db)?;
    assert!(!after.contains(&PALANTIR.to_owned()));
    assert!(after.contains(&DATABRICKS.to_owned()));
    assert_eq!(after.len(), before.len() - 1);
    Ok(())
}

#[tokio::test]
async fn the_end_of_a_scan_counts_the_boards_that_failed_and_the_next_scan_reads_them() -> Outcome {
    let boards = Boards::default();
    boards.set(DATABRICKS_API, board_of("databricks", &["Engineer"]));
    boards.set(STRIPE_API, Page::Status(403));
    let app = App::with_registry(boards, &[DATABRICKS, STRIPE, MEESHO]).await?;
    assert_eq!(app.last_scan().await?, Value::Null);
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    let of_meesho =
        json!({ "url": MEESHO, "source": "lever", "company": "Meesho", "failure": "board_closed" });
    let of_stripe = json!({ "url": STRIPE, "source": "greenhouse", "company": "Stripe", "failure": "board_refused" });
    assert_eq!(
        app.last_scan().await?,
        json!({
            "read": 1,
            "new_jobs": 1,
            "unread": [of_meesho, of_stripe],
            "read_none": false,
            "not_wanted": 0,
            "is_search_old": false,
            "empty_titles": [],
        })
    );
    assert_eq!(app.titles(json!({})).await?, ["Engineer"]);

    app.boards
        .set(STRIPE_API, board_of("stripe", &["Accountant"]));
    app.scan().await?;
    assert_eq!(
        app.last_scan().await?,
        json!({
            "read": 2,
            "new_jobs": 1,
            "unread": [of_meesho],
            "read_none": false,
            "not_wanted": 0,
            "is_search_old": false,
            "empty_titles": [],
        })
    );
    assert_eq!(app.companies().await?.len(), 2);
    Ok(())
}

#[test]
fn the_followed_boards_come_first_in_the_order_the_user_followed_them() -> Outcome {
    let folder = TempDir::new()?;
    Store::open(folder.path())?.close()?;
    let db = Connection::open(folder.path().join(FILE_NAME))?;
    let shipped = sources::enabled(&db)?;
    let last_row = shipped.last().ok_or("no board")?;
    sources::follow(&db, &last_row.url, &last_row.source, 1)?;
    sources::follow(&db, PALANTIR, "lever", 2)?;
    sources::follow(&db, &last_row.url, &last_row.source, 3)?;
    let followed = [last_row.url.as_str(), PALANTIR];
    for boards in [sources::enabled(&db)?, sources::followed(&db)?] {
        let first: Vec<_> = boards.iter().take(2).map(|board| &board.url).collect();
        assert_eq!(first, followed);
    }
    assert_eq!(sources::enabled(&db)?.len(), shipped.len() + 1);
    Ok(())
}

#[tokio::test]
async fn a_scan_counts_the_jobs_it_kept_as_new_and_the_others_as_not_wanted() -> Outcome {
    let boards = Boards::default();
    let titles = ["Engineer", "Accountant", "Nurse", "Engineer II"];
    boards.set(DATABRICKS_API, board_of("databricks", &titles));
    boards.set(STRIPE_API, board_of("stripe", &["Accountant"]));
    let app = App::with_registry(boards, &[DATABRICKS, STRIPE]).await?;
    app.call("prefs.save", json!({ "titles": ["Engineer"] }))
        .await?;
    let events = app.scan().await?;
    let mut notes = events
        .iter()
        .filter_map(|event| event["progress_note"].as_str());
    assert_eq!(notes.next_back(), Some("2/2/2"));
    assert_eq!(
        app.last_scan().await?,
        json!({
            "read": 2,
            "new_jobs": 2,
            "unread": [],
            "read_none": false,
            "not_wanted": 3,
            "is_search_old": false,
            "empty_titles": [],
        })
    );
    Ok(())
}

#[tokio::test]
async fn a_board_that_cuts_its_connection_among_the_first_ones_does_not_end_the_scan() -> Outcome {
    let boards = Boards::default();
    let slugs: Vec<String> = (0..20).map(|number| format!("acme{number}")).collect();
    for slug in &slugs {
        let api = format!("boards-api.greenhouse.io/v1/boards/{slug}/jobs?content=true");
        boards.set(&api, board_of(slug, &["Engineer"]));
    }
    let cut = "boards-api.greenhouse.io/v1/boards/acme0/jobs?content=true";
    boards.set(cut, Page::Cut);
    let app = App::open(boards).await?;
    for slug in &slugs {
        app.follow(&[&format!("https://boards.greenhouse.io/{slug}")])
            .await?;
    }
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.jobs(json!({})).await?.len(), 19);
    let unread = &app.last_scan().await?["unread"];
    let expected = json!([{
        "url": "https://boards.greenhouse.io/acme0",
        "source": "greenhouse",
        "company": null,
        "failure": "board_unreachable",
    }]);
    assert_eq!(*unread, expected);
    Ok(())
}

#[tokio::test]
async fn a_first_scan_that_reads_no_board_says_so_and_a_board_with_no_job_is_a_read_one() -> Outcome
{
    let boards = Boards::default();
    boards.set(DATABRICKS_API, Page::Status(500));
    boards.set(STRIPE_API, Page::Text("<html>We moved</html>".to_owned()));
    let app = App::with_registry(boards, &[DATABRICKS, STRIPE]).await?;
    app.scan().await?;
    let last_scan = app.last_scan().await?;
    assert_eq!(last_scan["read_none"], true);
    assert_eq!(last_scan["unread"].as_array().map(Vec::len), Some(2));
    assert_eq!(app.titles(json!({})).await?, Vec::<String>::new());

    app.boards.set(STRIPE_API, board_of("stripe", &[]));
    app.scan().await?;
    let last_scan = app.last_scan().await?;
    assert_eq!(last_scan["read_none"], false);
    assert_eq!(last_scan["unread"].as_array().map(Vec::len), Some(1));
    Ok(())
}

#[tokio::test]
async fn a_silent_board_holds_up_no_other_board_and_hides_none_of_their_jobs() -> Outcome {
    let boards = Boards::default();
    let links: Vec<String> = (0..20)
        .map(|number| format!("https://boards.greenhouse.io/acme{number}"))
        .collect();
    for number in 1..links.len() {
        let slug = format!("acme{number}");
        let api = format!("boards-api.greenhouse.io/v1/boards/{slug}/jobs?content=true");
        boards.set(&api, board_of(&slug, &["Engineer"]));
    }
    let silent = "boards-api.greenhouse.io/v1/boards/acme0/jobs?content=true";
    boards.set(silent, Page::Never);
    let app = App::open(boards).await?;
    app.follow(&links.iter().map(String::as_str).collect::<Vec<_>>())
        .await?;
    let mut events = app.ctx.events.subscribe();
    let asked = app.call("scan.run", json!({})).await?;
    let all_but_1 = async {
        while serde_json::to_value(events.recv().await?)?["progress_note"] != "19/20/19" {}
        Ok::<_, Box<dyn Error>>(())
    };
    let limit = Deadline::lasting(Duration::from_secs(15));
    Clock::start(0).within(limit, all_but_1).await??;
    assert_eq!(app.jobs(json!({})).await?.len(), 19);
    app.call("operations.cancel", json!({ "id": asked["id"] }))
        .await?;
    assert_eq!(
        last(&ended(&mut events, &asked["id"]).await?, "state"),
        "cancelled"
    );
    assert_eq!(app.jobs(json!({})).await?.len(), 19, "what it kept stays");
    Ok(())
}

#[tokio::test]
async fn with_no_network_a_scan_gives_up_after_its_first_boards() -> Outcome {
    let app = App::open(Boards::default()).await?;
    let links: Vec<String> = (0..100)
        .map(|number| format!("https://boards.greenhouse.io/acme{number}"))
        .collect();
    app.follow(&links.iter().map(String::as_str).collect::<Vec<_>>())
        .await?;
    let asked = Arc::new(Mutex::new(0));
    let count = asked.clone();
    let mut offline = app.server.network();
    offline.lookup = Arc::new(move |_| {
        *count.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        Box::pin(async { Err(std::io::Error::other("no network")) })
    });
    app.ctx.store.close()?;
    let (ctx, _seam) = core(app.folder.path(), offline, NOW)?;
    tokio::spawn(dispatch_loop(ctx.clone()));
    let dispatcher = Dispatcher::start(ACTIONS, || ctx.clone())?;
    let mut events = ctx.events.subscribe();
    let scan = dispatcher.dispatch("scan.run", json!({})).await?;
    let events = ended(&mut events, &scan["id"]).await?;
    assert_eq!(last(&events, "error_code"), "network");
    let asked = *asked.lock().unwrap_or_else(PoisonError::into_inner);
    assert!((16..32).contains(&asked), "{asked} lookups for 100 boards");
    Ok(())
}

#[tokio::test]
async fn a_followed_board_gets_its_company_s_name_from_its_own_page_once() -> Outcome {
    let boards = Boards::default();
    let job = lever_job("a", "Engineer", "Pune", NOW - DAY);
    boards.set(PALANTIR_API, Page::Text(json!([job]).to_string()));
    let page = "jobs.lever.co/palantir";
    let title = "<title>Palantir Technologies</title>";
    boards.set(page, Page::Text(title.to_owned()));
    let app = App::open(boards).await?;
    app.follow(&[PALANTIR]).await?;
    app.scan().await?;
    app.scan().await?;
    let named = BTreeSet::from(["Palantir Technologies".to_owned()]);
    assert_eq!(app.companies().await?, named);
    assert_eq!(app.followed().await?[0]["company"], "Palantir Technologies");
    let asked = app.server.paths().into_iter();
    assert_eq!(asked.filter(|path| path == "/palantir").count(), 1);
    Ok(())
}
