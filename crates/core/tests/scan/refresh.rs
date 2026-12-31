//! What a scan does with a job the app already has, when its board changed the posting.

use findsyoujobs_fake_llm::FakeLlm;
use findsyoujobs_store::Connection;

use super::model::{connect_to, streamed};
use super::price::price;
use super::*;

const BAMBOO: &str = "https://acme.bamboohr.com/careers";
const BAMBOO_API: &str = "acme.bamboohr.com/careers/list";
const PUBLISHED: &str = "2026-12-20T00:00:00Z";
const REPLY: &str = "===SCORE===\n80\n===REASONS===\n- fit | You ran one | \"billing service\"\n===BREAKDOWN===\nBackend\n";

fn engineer(title: &str, place: &str, text: &str) -> Value {
    let mut job = greenhouse_job(1, title, place, PUBLISHED);
    job["content"] = json!(format!("{DUTIES} {text}"));
    job
}

/// 1 job on a board, kept and scored.
async fn scored() -> Result<(App, FakeLlm), Box<dyn Error>> {
    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &[engineer("Engineer", "Pune", "")]);
    scored_on(boards, GREENHOUSE, "billing service").await
}

/// The only job the app keeps of a board, scored for a reason that quotes its posting.
pub async fn scored_on(
    boards: Boards,
    followed: &str,
    quote: &str,
) -> Result<(App, FakeLlm), Box<dyn Error>> {
    let app = App::open(boards).await?;
    app.follow(&[followed]).await?;
    app.scan().await?;
    let fake = FakeLlm::start().await?;
    connect_to(&fake, &app.ctx).await?;
    app.call("llm.routes.set", json!({ "kind": "extract" }))
        .await?;
    let resume = json!({ "markdown": "# Asha", "source_format": "typed", "source_filename": null });
    app.call("resume.save", resume).await?;
    score(&app, &fake, quote).await?;
    assert_eq!(only_job(&app).await?["fit"]["score"], 80);
    Ok((app, fake))
}

async fn score(app: &App, fake: &FakeLlm, quote: &str) -> Outcome {
    fake.script(streamed(&REPLY.replace("billing service", quote)));
    let mut events = app.ctx.events.subscribe();
    let open = json!({ "shows_older": true });
    let list = app.call("jobs.list", open).await?;
    let press = json!({ "jobs": list["to_score"], "price": price(&list) });
    app.call("scoring.run", press).await?;
    let newest = json!({ "kind": "score", "limit": 1 });
    let asked = app.call("operations.list", newest).await?;
    let id = asked["operations"][0]["id"].clone();
    ended(&mut events, &id).await.map(drop)
}

/// The only job of the list that the app has a text of.
pub async fn only_job(app: &App) -> Result<Value, Box<dyn Error>> {
    let mut jobs = app.jobs(json!({})).await?;
    jobs.retain(|job| job["text_error"].is_null());
    let [row] = &jobs[..] else {
        return Err(format!("{} jobs, not 1", jobs.len()).into());
    };
    Ok(app.call("jobs.get", json!({ "id": row["id"] })).await?)
}

/// The words that a search looks in, and the title each job has.
async fn searchable(app: &App) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    let read = |db: &Connection| {
        let mut rows = db.prepare("SELECT title, search_text FROM jobs ORDER BY title")?;
        let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    };
    Ok(app.ctx.store.read(read).await?)
}

#[tokio::test]
async fn a_changed_posting_replaces_the_kept_one_and_makes_its_score_old() -> Outcome {
    let (app, fake) = scored().await?;
    let before = only_job(&app).await?;
    assert_eq!(before["fit"]["out_of_date"], Value::Null);

    let pay =
        "<div class=\"title\">Pay</div><div class=\"pay-range\">$120,000 to $150,000 USD</div>";
    let text = format!("You also run Kafka.{pay}");
    let changed = engineer("Staff Engineer", "Remote - India", &text);
    app.boards.list(GREENHOUSE_API, &[changed]);
    app.seam.move_wall(DAY + 1);
    app.scan().await?;
    let after = only_job(&app).await?;
    assert_eq!(after["id"], before["id"]);
    assert_eq!(after["title"], "Staff Engineer");
    assert_eq!(after["location"], "Remote - India");
    assert_eq!(after["workplace"], "remote");
    assert_eq!(after["pay"]["max"], 150_000);
    let description = after["description"].as_str().unwrap_or_default();
    assert!(description.contains("You also run Kafka."), "{description}");
    assert_eq!(after["fit"]["score"], 80);
    assert_eq!(after["fit"]["out_of_date"], "posting");
    let list = app
        .call("jobs.list", json!({ "search": "staff india" }))
        .await?;
    assert_eq!(list["to_score"], json!([before["id"]]));
    assert_eq!(list["jobs"][0]["is_new"], false, "it was found a day ago");
    assert_eq!(app.titles(json!({ "search": "pune" })).await?.len(), 0);

    score(&app, &fake, "billing service").await?;
    app.scan().await?;
    let again = only_job(&app).await?;
    assert_eq!(again["fit"]["out_of_date"], Value::Null);
    assert_eq!(
        app.call("jobs.list", json!({})).await?["to_score"],
        json!([])
    );
    Ok(())
}

#[tokio::test]
async fn a_changed_posting_leaves_the_trash_and_the_application_as_the_user_left_them() -> Outcome {
    let boards = Boards::default();
    let jobs = |first: &str, second: &str| {
        [
            greenhouse_job(1, first, "Pune", PUBLISHED),
            greenhouse_job(2, second, "Pune", PUBLISHED),
        ]
    };
    boards.list(GREENHOUSE_API, &jobs("Trashed", "Tracked"));
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let mut ids = Vec::new();
    for job in app.jobs(json!({})).await? {
        ids.push((job["title"].clone(), job["id"].clone()));
    }
    ids.sort_by_key(|(title, _)| title.to_string());
    let [(_, tracked), (_, trashed)] = &ids[..] else {
        return Err("not 2 jobs".into());
    };
    let trashed = app.call("jobs.trash", json!({ "id": trashed })).await?;
    let link = app.call("jobs.get", json!({ "id": tracked })).await?["url"].clone();
    let application = json!({
        "title": "Tracked", "company": "Acme", "stage": "applied", "applied_at": NOW, "url": link,
    });
    app.call("applications.add_manual", application).await?;

    app.boards
        .list(GREENHOUSE_API, &jobs("Trashed 2", "Tracked 2"));
    app.scan().await?;
    let now = app.call("jobs.get", json!({ "id": trashed["id"] })).await?;
    assert_eq!(now["title"], "Trashed 2");
    assert_eq!(now["trashed_at"], trashed["trashed_at"]);
    let now = app.call("jobs.get", json!({ "id": tracked })).await?;
    assert_eq!(now["title"], "Tracked 2");
    assert_eq!(now["is_tracked"], true);
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(
        list["counts"],
        json!({ "all": 0, "new": 0, "closed": 0, "trashed": 1, "left_out": 0 })
    );
    Ok(())
}

#[tokio::test]
async fn a_board_that_lists_1_link_in_2_places_changes_nothing_at_the_next_scan() -> Outcome {
    let (app, _fake) = scored().await?;
    let twice = [
        engineer("Engineer", "Pune", ""),
        engineer("Engineer", "Berlin", ""),
    ];
    app.boards.list(GREENHOUSE_API, &twice);
    for _ in 0..2 {
        app.scan().await?;
        let job = only_job(&app).await?;
        assert_eq!(job["location"], "Pune");
        assert_eq!(job["fit"]["out_of_date"], Value::Null);
    }
    Ok(())
}

#[tokio::test]
async fn a_role_the_user_said_is_different_stays_so_when_its_posting_changes() -> Outcome {
    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &[engineer("Engineer", "Pune", "")]);
    boards.list(LEVER_API, &[lever_job("a", "Engineer", "Pune", NOW - DAY)]);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, LEVER]).await?;
    app.scan().await?;
    let jobs = app.jobs(json!({})).await?;
    assert_eq!(jobs[0]["is_duplicate"], true);
    let pair = json!({ "id": jobs[0]["id"], "other_id": jobs[1]["id"] });
    app.call("jobs.dismiss_duplicate", pair).await?;
    app.boards.list(
        GREENHOUSE_API,
        &[engineer("Engineer", "Pune", "Now with Kafka.")],
    );
    app.scan().await?;
    let jobs = app.jobs(json!({})).await?;
    assert_eq!(jobs[0]["is_duplicate"], false);
    assert_eq!(jobs[1]["is_duplicate"], false);
    Ok(())
}

#[tokio::test]
async fn every_way_a_job_is_kept_or_changed_fills_the_words_a_search_looks_in() -> Outcome {
    let boards = Boards::default();
    let bamboo = |title: &str| {
        let listed = json!({ "id": "7", "jobOpeningName": title, "location": { "city": "Oslo" } });
        json!({ "result": [listed] }).to_string()
    };
    let whole = json!({ "result": { "jobOpening": { "description": DUTIES } } });
    boards.set(BAMBOO_API, Page::Text(bamboo("Paged one")));
    boards.set(
        "acme.bamboohr.com/careers/7/detail",
        Page::Text(whole.to_string()),
    );
    boards.list(GREENHOUSE_API, &[engineer("Listed one", "Pune", "")]);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, BAMBOO]).await?;
    app.scan().await?;
    for (title, field, posting) in [
        ("Linked one", "url", "https://jobs.example/1"),
        ("Typed one", "text", DUTIES),
    ] {
        let mut input =
            json!({ "title": title, "company": "Acme", "stage": "applied", "applied_at": NOW });
        input[field] = json!(posting);
        app.call("applications.add_manual", input).await?;
    }
    let row = |title: &str, words: &str| (title.to_owned(), words.to_owned());
    assert_eq!(
        searchable(&app).await?,
        [
            row("Linked one", "linked one acme"),
            row("Listed one", "listed one acme pune"),
            row("Paged one", "paged one acme oslo"),
            row("Typed one", "typed one acme"),
        ]
    );

    app.boards
        .list(GREENHOUSE_API, &[engineer("Listed two", "Pune", "")]);
    app.boards.set(BAMBOO_API, Page::Text(bamboo("Paged two")));
    app.scan().await?;
    assert_eq!(
        searchable(&app).await?,
        [
            row("Linked one", "linked one acme"),
            row("Listed two", "listed two acme pune"),
            row("Paged two", "paged two acme oslo"),
            row("Typed one", "typed one acme"),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_search_finds_a_changed_posting_by_its_new_words_alone() -> Outcome {
    let boards = Boards::default();
    boards.list(
        GREENHOUSE_API,
        &[engineer("Engineer", "Pune", "You run Redis.")],
    );
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let found = async |search: &str| app.titles(json!({ "search": search })).await;
    assert_eq!(found("redis").await?, ["Engineer"]);
    assert_eq!(found("poona").await?, ["Engineer"]);
    app.boards.list(
        GREENHOUSE_API,
        &[engineer("Engineer", "Berlin", "You run Kafka.")],
    );
    app.scan().await?;
    for (search, expected) in [
        ("redis", vec![]),
        ("poona", vec![]),
        ("kafka", vec!["Engineer"]),
        ("berlin", vec!["Engineer"]),
    ] {
        assert_eq!(found(search).await?, expected, "{search}");
    }
    Ok(())
}

#[tokio::test]
async fn a_posting_whose_text_alone_changes_stays_in_step_with_the_search() -> Outcome {
    let boards = Boards::default();
    let saying = |text: &str| [engineer("Engineer", "Pune", text)];
    boards.list(GREENHOUSE_API, &saying("You run Redis. Rustの実践"));
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let found = async |search: &str| app.titles(json!({ "search": search })).await;
    for word in ["redis", "rust", "実践"] {
        assert_eq!(found(word).await?, ["Engineer"], "{word}");
    }
    for (text, now, before) in [
        (
            "You run Kafka. Goの開発",
            ["kafka", "go", "開発"],
            ["redis", "rust", "実践"],
        ),
        (
            "You run Spark in plain words.",
            ["spark", "run", "plain"],
            ["kafka", "go", "開発"],
        ),
        (
            "You run Flink. Elmの保守",
            ["flink", "elm", "保守"],
            ["spark", "plain", "開発"],
        ),
    ] {
        app.boards.list(GREENHOUSE_API, &saying(text));
        app.scan().await?;
        for word in now {
            assert_eq!(found(word).await?, ["Engineer"], "{word} of {text}");
        }
        for word in before {
            assert_eq!(found(word).await?, [""; 0], "{word} before {text}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r5_10_a_job_left_out_for_its_age_comes_into_the_list_when_its_board_posts_it_again()
-> Outcome {
    let posted = |at: &str| [greenhouse_job(1, "Engineer", "Pune", at)];
    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &posted("2026-10-01T00:00:00Z"));
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.call("prefs.save", json!({ "freshness_days": 14 }))
        .await?;
    app.scan().await?;
    assert_eq!(app.titles(json!({})).await?, [""; 0]);
    app.boards
        .list(GREENHOUSE_API, &posted("2026-12-24T00:00:00Z"));
    app.scan().await?;
    let again = only_job(&app).await?;
    let new_date = NOW - 9 * 60 * 60 * 1_000;
    assert_eq!(again["posted_at"], new_date);
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(list["to_score"].as_array().map(Vec::len), Some(1));

    let mut undated = greenhouse_job(1, "Engineer", "Berlin", "");
    undated["first_published"] = Value::Null;
    app.boards.list(GREENHOUSE_API, &[undated]);
    app.scan().await?;
    let undated = only_job(&app).await?;
    assert_eq!(
        (&undated["location"], &undated["posted_at"]),
        (&json!("Berlin"), &json!(new_date)),
        "a board that names no date leaves the one it named"
    );
    Ok(())
}

#[tokio::test]
async fn a_new_date_alone_leaves_the_score_as_it_is() -> Outcome {
    let (app, _fake) = scored().await?;
    let mut again = engineer("Engineer", "Pune", "");
    again["first_published"] = json!("2026-12-23T00:00:00Z");
    app.boards.list(GREENHOUSE_API, &[again]);
    app.scan().await?;
    let job = only_job(&app).await?;
    assert_eq!(job["posted_at"], NOW - DAY - 9 * 60 * 60 * 1_000);
    assert_eq!(job["fit"]["out_of_date"], Value::Null);
    Ok(())
}
