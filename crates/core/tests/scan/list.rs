//! What `jobs.list` answers for each tab, filter, search, order and page.

use super::*;
use findsyoujobs_sources::words::words;

/// 6 jobs: 2 from this week, 1 with no date, 1 from 20 days ago, 1 from 40 days ago and 1 that its
/// board has closed.
async fn filled() -> Result<App, Box<dyn Error>> {
    let boards = Boards::default();
    let mut paid = greenhouse_job(1, "Rust Engineer", "Remote - India", "2026-12-23T00:00:00Z");
    let pay =
        "<div class=\"title\">Pay</div><div class=\"pay-range\">$120,000 to $150,000 USD</div>";
    paid["content"] = json!(format!("{DUTIES} You meet the team in Bangalore.{pay}"));
    let mut undated = greenhouse_job(3, "No date", "Pune", "");
    undated["content"] = json!(format!("{DUTIES} You run KAFKA for the whole company."));
    let jobs = [
        paid,
        greenhouse_job(2, "Designer", "Hybrid - São Paulo", "2026-12-22T00:00:00Z"),
        undated,
        greenhouse_job(4, "20 days old", "Pune", "2026-12-04T09:00:00Z"),
        greenhouse_job(5, "40 days old", "Pune", "2026-11-14T09:00:00Z"),
    ];
    let gone = greenhouse_job(6, "Gone", "Pune", "2026-12-21T00:00:00Z");
    boards.list(GREENHOUSE_API, &[&jobs[..], &[gone]].concat());
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    app.boards.list(GREENHOUSE_API, &jobs);
    app.seam.move_wall(1);
    app.scan().await?;
    Ok(app)
}

#[tokio::test]
async fn the_list_puts_older_jobs_last_and_leaves_closed_ones_to_their_own_tab() -> Outcome {
    let app = filled().await?;
    let list = app.call("jobs.list", json!({})).await?;
    let rows: Vec<_> = list["jobs"]
        .as_array()
        .ok_or("no jobs")?
        .iter()
        .map(|job| {
            (
                job["title"].as_str().unwrap_or(""),
                job["is_older"] == json!(true),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("Rust Engineer", false),
            ("Designer", false),
            ("No date", false),
            ("20 days old", true),
            ("40 days old", true),
        ]
    );
    assert_eq!(list["older"], 2);
    assert_eq!(
        list["counts"],
        json!({ "all": 3, "new": 0, "closed": 1, "trashed": 0, "left_out": 0 }),
        "the 2 older ones wait in the fold"
    );
    let open = app
        .call("jobs.list", json!({ "shows_older": true }))
        .await?;
    assert_eq!(
        (&open["counts"]["all"], &open["older"]),
        (&json!(5), &json!(2))
    );
    assert_eq!(list["unfiltered"], 5, "the closed job is not in it");
    assert_eq!(
        app.titles(json!({ "sort": "newest", "reversed": true }))
            .await?,
        [
            "Designer",
            "Rust Engineer",
            "No date",
            "40 days old",
            "20 days old"
        ]
    );
    let closed = app.call("jobs.list", json!({ "tab": "closed" })).await?;
    assert_eq!(closed["older"], 0);
    assert_eq!(closed["jobs"].as_array().map(Vec::len), Some(1));
    assert_eq!(closed["jobs"][0]["title"], "Gone");
    assert_eq!(closed["jobs"][0]["is_older"], false);
    Ok(())
}

#[tokio::test]
async fn each_filter_narrows_the_rows_the_counts_and_the_fold_together() -> Outcome {
    let app = filled().await?;
    for (query, titles, older, hidden) in [
        (
            json!({ "posted_within_days": 30 }),
            vec!["Rust Engineer", "Designer", "No date", "20 days old"],
            1,
            1,
        ),
        (json!({ "posted_within_days": 1 }), vec!["No date"], 0, 4),
        (
            json!({ "without_workplaces": ["remote", "hybrid"] }),
            vec!["No date", "20 days old", "40 days old"],
            2,
            2,
        ),
        (
            json!({ "only_with_pay": true }),
            vec!["Rust Engineer"],
            0,
            4,
        ),
        (json!({ "search": "são DESIGN" }), vec!["Designer"], 0, 0),
        (json!({ "search": "SÃO acme" }), vec!["Designer"], 0, 0),
        (
            json!({ "search": "acme old", "posted_within_days": 30 }),
            vec!["20 days old"],
            0,
            1,
        ),
        (json!({ "search": "sampa" }), vec!["Designer"], 0, 0),
        (
            json!({ "search": "poona" }),
            vec!["No date", "20 days old", "40 days old"],
            2,
            0,
        ),
        (json!({ "search": "Poona date" }), vec!["No date"], 0, 0),
        (
            json!({ "search": "bangalore" }),
            vec!["Rust Engineer"],
            0,
            0,
        ),
        (
            json!({ "search": "Bengaluru" }),
            vec!["Rust Engineer"],
            0,
            0,
        ),
        (json!({ "search": "kafka" }), vec!["No date"], 0, 0),
        (json!({ "search": "Kafka engineer" }), vec![], 0, 0),
        (
            json!({ "search": "kafka acme pune" }),
            vec!["No date"],
            0,
            0,
        ),
        (json!({ "search": "kafk" }), vec![], 0, 0),
        (
            json!({ "search": "  " }),
            vec![
                "Rust Engineer",
                "Designer",
                "No date",
                "20 days old",
                "40 days old",
            ],
            2,
            0,
        ),
        (json!({ "search": "100%" }), vec![], 0, 0),
    ] {
        let list = app.call("jobs.list", query.clone()).await?;
        assert_eq!(app.titles(query.clone()).await?, titles, "{query}");
        assert_eq!(list["counts"]["all"], titles.len() - older, "{query}");
        assert_eq!(list["older"], older, "{query}");
        assert_eq!(list["hidden"], hidden, "{query}");
        assert_eq!(list["unfiltered"], 5, "{query}");
    }
    let closed = json!({ "tab": "closed", "only_with_pay": true });
    let closed = app.call("jobs.list", closed).await?;
    assert_eq!(
        (&closed["counts"]["closed"], &closed["hidden"]),
        (&json!(0), &json!(1))
    );
    let trashed = json!({ "tab": "trashed", "only_with_pay": true });
    assert_eq!(app.call("jobs.list", trashed).await?["hidden"], 0);
    Ok(())
}

#[tokio::test]
async fn a_job_is_new_if_a_scan_after_the_first_one_found_it() -> Outcome {
    let boards = Boards::default();
    let job = |number, title| greenhouse_job(number, title, "Pune", "2026-12-23T00:00:00Z");
    boards.list(GREENHOUSE_API, &[job(1, "First")]);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let new = async || app.titles(json!({ "tab": "new" })).await;
    assert_eq!(new().await?, [""; 0]);

    app.boards
        .list(GREENHOUSE_API, &[job(1, "First"), job(2, "Second")]);
    app.seam.move_wall(1);
    app.scan().await?;
    assert_eq!(new().await?, ["Second"]);
    app.seam.move_wall(1);
    app.scan().await?;
    assert_eq!(new().await?, ["Second"], "a third scan takes no tag away");
    Ok(())
}

#[tokio::test]
async fn a_first_scan_that_read_no_board_makes_no_job_of_the_next_scan_new() -> Outcome {
    let boards = Boards::default();
    boards.set(GREENHOUSE_API, Page::Status(500));
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;

    let job = |number, title| greenhouse_job(number, title, "Pune", "2026-12-23T00:00:00Z");
    app.boards.list(GREENHOUSE_API, &[job(1, "First")]);
    app.seam.move_wall(1);
    app.scan().await?;
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(
        (&list["counts"]["all"], &list["counts"]["new"]),
        (&json!(1), &json!(0))
    );
    assert_eq!(
        app.call("nudges.next", json!({})).await?["nudge"],
        Value::Null
    );

    app.boards
        .list(GREENHOUSE_API, &[job(1, "First"), job(2, "Second")]);
    app.seam.move_wall(1);
    app.scan().await?;
    assert_eq!(app.titles(json!({ "tab": "new" })).await?, ["Second"]);
    Ok(())
}

#[tokio::test]
async fn a_first_scan_the_user_stopped_makes_no_job_of_the_next_scan_new() -> Outcome {
    let boards = Boards::default();
    let job = greenhouse_job(1, "First", "Pune", "2026-12-23T00:00:00Z");
    boards.list(GREENHOUSE_API, &[job]);
    boards.set(LEVER_API, Page::Never);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, LEVER]).await?;
    let mut events = app.ctx.events.subscribe();
    let asked = app.call("scan.run", json!({})).await?;
    app.heard(&mut events, "1/2/1").await?;
    app.call("operations.cancel", json!({ "id": asked["id"] }))
        .await?;
    ended(&mut events, &asked["id"]).await?;

    let second = lever_job("a", "Second", "Pune", NOW - DAY);
    app.boards.list(LEVER_API, &[second]);
    app.seam.move_wall(1);
    app.scan().await?;
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(
        (&list["counts"]["all"], &list["counts"]["new"]),
        (&json!(2), &json!(0))
    );
    Ok(())
}

#[tokio::test]
async fn the_pages_of_the_list_join_into_the_whole_list() -> Outcome {
    let app = filled().await?;
    let whole = app.jobs(json!({})).await?;
    let mut joined = app.jobs(json!({ "limit": 3 })).await?;
    joined.extend(app.jobs(json!({ "offset": 3, "limit": 3 })).await?);
    assert_eq!(joined, whole);
    Ok(())
}

#[tokio::test]
async fn a_row_carries_its_place_its_pay_and_its_date() -> Outcome {
    let app = filled().await?;
    let row = &app.jobs(json!({ "limit": 1 })).await?[0];
    assert_eq!(row["company"], "Acme");
    assert_eq!(row["location"], "Remote - India");
    assert_eq!(row["workplace"], "remote");
    assert_eq!(row["names_place"], true);
    assert_eq!(row["source"], "greenhouse");
    assert_eq!(row["posted_at"], 1_797_984_000_000_i64);
    assert_eq!(row["is_new"], false);
    assert_eq!(
        row["pay"],
        json!({ "min": 120_000, "max": 150_000, "currency": "USD", "text": "Pay $120,000 to $150,000 USD" })
    );
    Ok(())
}

#[tokio::test]
async fn r5_10_a_job_that_names_no_place_says_so_in_the_list_and_on_its_page() -> Outcome {
    let boards = Boards::default();
    let places = [
        ("Pune, India", true),
        ("Remote - EMEA", true),
        ("Worldwide", true),
        ("Embassy Tech Village", true),
        ("", false),
        ("Remote", false),
        ("Hybrid", false),
        ("Multiple locations", false),
    ];
    let jobs: Vec<Value> = places
        .iter()
        .zip(1..)
        .map(|((place, _), at)| greenhouse_job(at, "Engineer", place, "2026-12-22T00:00:00Z"))
        .collect();
    boards.list(GREENHOUSE_API, &jobs);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let rows = app.jobs(json!({})).await?;
    for (place, names_place) in places {
        let row = rows.iter().find(|row| row["location"] == place);
        let row = row.ok_or(place)?;
        assert_eq!(row["names_place"], names_place, "{place}");
        let job = app.call("jobs.get", json!({ "id": row["id"] })).await?;
        assert_eq!(job["names_place"], names_place, "{place}");
    }
    Ok(())
}

#[tokio::test]
async fn a_trashed_job_leaves_every_other_tab_and_no_scan_brings_it_back() -> Outcome {
    let app = filled().await?;
    let id = app.jobs(json!({})).await?[0]["id"].clone();
    let trashed = app.call("jobs.trash", json!({ "id": id })).await?;
    assert_eq!(trashed["trashed_at"], NOW + 1);
    app.scan().await?;
    let list = app.call("jobs.list", json!({ "tab": "trashed" })).await?;
    assert_eq!(
        list["counts"],
        json!({ "all": 2, "new": 0, "closed": 1, "trashed": 1, "left_out": 0 })
    );
    assert_eq!(list["jobs"][0]["id"], id);
    assert_eq!(app.titles(json!({ "limit": 1 })).await?, ["Designer"]);
    let restored = app.call("jobs.restore", json!({ "id": id })).await?;
    assert_eq!(restored["trashed_at"], Value::Null);
    assert_eq!(app.titles(json!({ "limit": 1 })).await?, ["Rust Engineer"]);
    Ok(())
}

/// Logs an application the user sent outside the app, by the posting's `url` or its `text`.
async fn log(app: &App, title: &str, field: &str, posting: &Value) -> Outcome {
    let mut input =
        json!({ "title": title, "company": "Acme", "stage": "applied", "applied_at": NOW });
    input[field] = posting.clone();
    app.call("applications.add_manual", input).await?;
    Ok(())
}

#[tokio::test]
async fn a_closed_job_the_user_trashed_is_in_the_trash_alone() -> Outcome {
    let app = filled().await?;
    let closed = app.jobs(json!({ "tab": "closed" })).await?;
    app.call("jobs.trash", json!({ "id": closed[0]["id"] }))
        .await?;
    assert_eq!(app.titles(json!({ "tab": "trashed" })).await?, ["Gone"]);
    let list = app.call("jobs.list", json!({ "tab": "closed" })).await?;
    assert_eq!(
        list["counts"],
        json!({ "all": 3, "new": 0, "closed": 0, "trashed": 1, "left_out": 0 })
    );
    Ok(())
}

#[tokio::test]
async fn a_job_with_an_application_leaves_every_tab_and_count() -> Outcome {
    let app = filled().await?;
    let jobs = app.jobs(json!({})).await?;
    let first = app
        .call("jobs.trash", json!({ "id": jobs[0]["id"] }))
        .await?;
    let second = app.call("jobs.get", json!({ "id": jobs[1]["id"] })).await?;
    log(&app, "Rust Engineer", "url", &first["url"]).await?;
    log(&app, "Designer", "url", &second["url"]).await?;
    app.scan().await?;
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(
        list["counts"],
        json!({ "all": 1, "new": 0, "closed": 1, "trashed": 0, "left_out": 0 })
    );
    assert_eq!(list["unfiltered"], 3);
    assert_eq!(list["jobs"][0]["title"], "No date");
    Ok(())
}

#[tokio::test]
async fn a_found_job_names_the_application_the_user_logged_for_the_same_role() -> Outcome {
    let boards = Boards::default();
    boards.list(
        GREENHOUSE_API,
        &[greenhouse_job(
            1,
            "Rust  engineer",
            "Pune",
            "2026-12-23T00:00:00Z",
        )],
    );
    let app = App::open(boards).await?;
    log(&app, "Rust Engineer", "text", &json!(DUTIES)).await?;
    let before = app.call("jobs.list", json!({})).await?;
    assert_eq!(before["unfiltered"], 0);
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let found = app.jobs(json!({})).await?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["is_duplicate"], true);
    let job = app
        .call("jobs.get", json!({ "id": found[0]["id"] }))
        .await?;
    assert_eq!(job["duplicates"][0]["is_tracked"], true);
    Ok(())
}

#[tokio::test]
async fn a_job_the_app_does_not_have_is_unknown_job() -> Outcome {
    let app = App::open(Boards::default()).await?;
    for action in ["jobs.get", "jobs.trash", "jobs.restore"] {
        let refused = app.call(action, json!({ "id": "nothing" })).await;
        let code = refused.map_err(|error| error.code());
        assert_eq!(code, Err(ErrorCode::UnknownJob), "{action}");
    }
    Ok(())
}

#[tokio::test]
async fn a_search_reads_the_whole_posting_and_each_name_of_a_city() -> Outcome {
    let saying = |number, title: &str, place: &str, text: &str| {
        let mut job = greenhouse_job(number, title, place, "2026-12-22T00:00:00Z");
        job["content"] = json!(format!("{DUTIES} {text}"));
        job
    };
    let boards = Boards::default();
    boards.list(
        GREENHOUSE_API,
        &[
            saying(1, "NYC Field Lead", "", ""),
            saying(2, "Nurse", "New York City, NY", ""),
            saying(
                3,
                "Barista",
                "Pune",
                "Our Café opens at 7. You know C++ and Node.js.",
            ),
            saying(
                4,
                "Seller",
                "",
                "東京で営業を担当する方を募集しています。Web開発もあります。",
            ),
            saying(5, "Keeper", "", "서울에서 일합니다."),
        ],
    );
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    for (search, expected) in [
        ("nyc", vec!["NYC Field Lead", "Nurse"]),
        ("ny", vec!["NYC Field Lead", "Nurse"]),
        ("cafe", vec!["Barista"]),
        ("CAFÉ", vec!["Barista"]),
        ("node.js c++", vec!["Barista"]),
        ("caf", vec!["Barista"]),
        ("営業", vec!["Seller"]),
        ("Web開発", vec!["Seller"]),
        ("担当 募集", vec!["Seller"]),
        ("担当 看護", vec![]),
        ("서울", vec!["Keeper"]),
        ("\"nurse\" AND", vec!["Nurse"]),
        ("nurse* NOT barista", vec![]),
        ("'); DROP TABLE jobs; --", vec![]),
    ] {
        let mut titles = app.titles(json!({ "search": search })).await?;
        titles.sort();
        assert_eq!(titles, expected, "{search}");
    }
    Ok(())
}

/// Whether a text holds each word, as `LIKE` with a border finds it: any sign but `a` to `z` and `0` to `9` ends
/// a word.
fn holds(text: &str, search: &str) -> bool {
    let text = text.to_ascii_lowercase();
    let is_border = |sign: Option<char>| !sign.is_some_and(|sign| sign.is_ascii_alphanumeric());
    search.to_lowercase().split_whitespace().all(|word| {
        text.match_indices(word).any(|(at, _)| {
            let (before, after) = (&text[..at], &text[at + word.len()..]);
            is_border(before.chars().next_back()) && is_border(after.chars().next())
        })
    })
}

#[tokio::test]
async fn a_search_finds_each_job_whose_text_holds_the_words_in_any_script() -> Outcome {
    let texts = [
        "SQLおよびPythonの実践的な習熟度。Snowflake Frontier、東京勤務",
        "熟悉Python编程和Linux系统，3年以上B2B销售经验",
        "SaaS영업 경험과 Slack사용 능력, AWS기반 서비스",
        "ทำงานกับSQLและExcelทุกวัน ทีมขายในกรุงเทพ",
        "Нужен Javaпрограммист, опыт разработки на Go, знание CRMсистем",
        "نبحث عن مهندسPython لديه خبرة فيSQL",
        "המשרה דורשת ידע בPython ובSalesforce",
        "हमें Pythonडेवलपर चाहिए, SQLका अनुभव",
        "Für unser Münchner Büro: SAPBeraterin, Größe L, Straße 5",
        "Votre résumé et vos cafés, développé à Paris, C++ exigé",
        "Python\u{2460}, SQL\u{b2}, \u{e0b7}Figma, Tableau\u{2122}, e\u{301}lan, node.js, C#",
        "Plain text on python, sql, saas and a manager of 24 people in R&D",
        "Pay is \u{20b9}24LPA or \u{20bd}90K, on \u{201c}Excel\u{201d}\u{2026}Word\u{2014}and Miro\u{2122}\u{a0}boards\u{2022}Jira",
        "Javascript, pythonic, saaspool, sqlite, managers",
        "Übergrößenträger für日本, абвг бвгд, ソフトウェアエンジニア",
        "Lager mit 500 m² Fläche, CO₂-Bilanz, H₂O und 10⁶ Zellen",
        "Cut CO₂e by 40%, a 120m² shop, 15 m²で働く",
    ];
    let jobs: Vec<Value> = (1..)
        .zip(texts)
        .map(|(number, text)| {
            let title = format!("Q{number:02}");
            let mut job = greenhouse_job(number, &title, "", "2026-12-22T00:00:00Z");
            job["content"] = json!(format!("{DUTIES} {text}"));
            job
        })
        .collect();
    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &jobs);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let queries = [
        "python",
        "sql",
        "snowflake",
        "snowflake frontier python",
        "frontier 東京",
        "東京",
        "東京勤務",
        "実践",
        "linux",
        "b2b",
        "3",
        "编程",
        "销售 python",
        "saas",
        "slack",
        "aws",
        "영업",
        "사용",
        "excel",
        "ทีมขาย",
        "กรุงเทพ",
        "java",
        "go",
        "crm",
        "программист",
        "разработ",
        "опыт go",
        "مهندس",
        "خبرة",
        "salesforce",
        "ידע",
        "अनुभव",
        "डेवलपर",
        "für",
        "münchner",
        "nchner",
        "büro",
        "sap",
        "größe",
        "übergrößenträger",
        "größenträger",
        "абвгд",
        "ソフトウェア",
        "エンジニア",
        "日本",
        "gr",
        "stra",
        "caf",
        "cafés",
        "développ",
        "résum",
        "sum",
        "figma",
        "tableau",
        "lan",
        "node",
        "js",
        "manager",
        "24",
        "r",
        "d",
        "python sql",
        "saas slack",
        "javascript",
        "jav",
        "ython",
        "pythonの",
        "m²",
        "co₂",
        "co₂ m²",
        "fläche m²",
        "h₂o",
        "10⁶",
    ];
    let mut wrong = Vec::new();
    for query in queries {
        let mut found = app.titles(json!({ "search": query })).await?;
        found.sort();
        for (number, text) in (1..).zip(texts) {
            let text = format!("{DUTIES} {text}");
            let is_found = found.contains(&format!("Q{number:02}"));
            let mut parts = query.split_whitespace();
            let is_in_it = parts.all(|part| text.to_lowercase().contains(part));
            if holds(&text, query) && !is_found || is_found && !is_in_it {
                wrong.push(format!("{query} in Q{number:02}: found is {is_found}"));
            }
        }
    }
    assert_eq!(wrong, [""; 0]);
    let mut missed = Vec::new();
    for (number, text) in (1..).zip(texts) {
        let title = format!("Q{number:02}");
        for word in words(text, &[]) {
            for (end, _) in word.char_indices().skip(1).chain([(word.len(), ' ')]) {
                let part = &word[..end];
                let found = app.titles(json!({ "search": part })).await?;
                if holds(text, part) && !found.contains(&title) {
                    missed.push(format!("{part} in {title}"));
                }
            }
        }
    }
    assert_eq!(missed, [""; 0]);
    assert_eq!(
        app.titles(json!({ "search": "co2 bilanz" })).await?,
        ["Q16"]
    );
    Ok(())
}
