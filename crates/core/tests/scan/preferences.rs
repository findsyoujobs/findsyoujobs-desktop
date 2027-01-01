use findsyoujobs_store::{MIGRATIONS, Store};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{
    App, Boards, DUTIES, GREENHOUSE, GREENHOUSE_API, LEVER, LEVER_API, NOW, Outcome, Page, last,
};

const PUBLISHED: &str = "2026-12-20T00:00:00Z";
const BAMBOO: &str = "https://acme.bamboohr.com";
const BAMBOO_API: &str = "acme.bamboohr.com/careers/list";

fn job(title: &str, fields: Value) -> Value {
    let link = title.replace(' ', "-");
    let mut job = json!({
        "absolute_url": format!("https://boards.greenhouse.io/acme/jobs/{link}"),
        "title": title,
        "company_name": "Acme",
        "location": { "name": "" },
        "first_published": PUBLISHED,
        "content": DUTIES,
    });
    for (name, value) in fields.as_object().into_iter().flatten() {
        job[name] = value.clone();
    }
    job
}

fn at(title: &str, place: &str) -> Value {
    job(title, json!({ "location": { "name": place } }))
}

impl App {
    /// The titles that a scan of `jobs` keeps when the user wants `prefs`, in the order of the board.
    async fn kept(jobs: &[Value], prefs: Value) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let boards = Boards::default();
        boards.list(GREENHOUSE_API, jobs);
        let app = App::open(boards).await?;
        app.call("settings.update", json!({ "country": "IN" }))
            .await?;
        app.call("prefs.save", prefs).await?;
        app.follow(&[GREENHOUSE]).await?;
        assert_eq!(last(&app.scan().await?, "state"), "succeeded");
        let kept = app.titles(json!({})).await?;
        let titles = jobs.iter().filter_map(|job| job["title"].as_str());
        let titles: Vec<String> = titles
            .filter(|title| kept.iter().any(|kept| kept == title))
            .map(str::to_owned)
            .collect();
        let followed = app.followed().await?;
        let left_out = (jobs.len() - titles.len()) as u64;
        assert_eq!(followed[0]["last_read"]["not_wanted"], left_out);
        Ok(titles)
    }
}

#[tokio::test]
async fn r5_10_a_scan_keeps_only_the_jobs_with_a_wanted_title() -> Outcome {
    let jobs = [
        job("Senior Backend Engineer", json!({})),
        job("Account Executive", json!({})),
        job("Back-end Engineer", json!({})),
        job("Data Scientist", json!({})),
    ];
    let prefs = json!({ "titles": ["Backend Engineer", "data scientist"] });
    assert_eq!(
        App::kept(&jobs, prefs).await?,
        [
            "Senior Backend Engineer",
            "Back-end Engineer",
            "Data Scientist"
        ]
    );
    Ok(())
}

#[tokio::test]
async fn r5_10_a_scan_keeps_the_places_the_user_picked_and_what_names_none() -> Outcome {
    let jobs = [
        at("in Pune", "Pune, Maharashtra, India"),
        at("in Bangalore", "Bangalore, KA"),
        at("in a suburb of Bengaluru", "Bellandur, Bengaluru, India"),
        at("in Mumbai", "Mumbai, India"),
        at("in New York", "New York, NY"),
        at("in New York or Pune", "New York, NY; Pune"),
        at("in India", "India"),
        at("nowhere", ""),
        at("in an unknown place", "Embassy Tech Village"),
        at("remote in India", "Remote, India"),
        at("remote in APAC", "Remote - APAC"),
        at("remote in the US", "Remote, United States"),
        at("remote", "Remote"),
    ];
    let pune = json!({ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" });
    assert_eq!(
        App::kept(&jobs, json!({ "places": [pune] })).await?,
        [
            "in Pune",
            "in a suburb of Bengaluru",
            "in New York or Pune",
            "in India",
            "nowhere",
            "in an unknown place",
            "remote in India",
            "remote in APAC",
            "remote",
        ]
    );
    let typed = json!({ "geonames_id": null, "label": "Bellandur", "kind": "typed" });
    assert_eq!(
        App::kept(&jobs[..8], json!({ "places": [typed] })).await?,
        ["in a suburb of Bengaluru", "nowhere"]
    );
    Ok(())
}

#[tokio::test]
async fn r5_37_the_places_decide_which_jobs_stay_and_the_users_country_removes_none() -> Outcome {
    let jobs = [
        at("in Berlin", "Berlin, Germany"),
        at("in Pune", "Pune, India"),
        at("in New York", "New York, NY"),
        at("remote in Germany", "Remote, Germany"),
        at("remote in India", "Remote, India"),
        at("remote in the US", "Remote, United States"),
        at("remote in EMEA", "Remote, EMEA"),
        at("remote", "Remote"),
    ];
    let germany = json!({ "geonames_id": 2_921_044, "label": "Germany", "kind": "country" });
    let india = json!({ "geonames_id": 1_269_750, "label": "India", "kind": "country" });
    let remote = json!({ "geonames_id": null, "label": "Remote", "kind": "remote" });
    let german = ["in Berlin", "remote in Germany", "remote in EMEA", "remote"];
    let indian = ["in Pune", "remote in India", "remote"];
    let both = [
        "in Berlin",
        "in Pune",
        "remote in Germany",
        "remote in India",
        "remote in EMEA",
        "remote",
    ];
    let all: Vec<&str> = jobs
        .iter()
        .filter_map(|job| job["title"].as_str())
        .collect();
    for (prefs, expected) in [
        (json!({ "places": [germany] }), &german[..]),
        (json!({ "places": [india, germany] }), &both),
        (json!({}), &indian),
        (json!({ "places": [india, remote] }), &indian),
        (json!({ "places": [remote] }), &all[3..]),
        (json!({ "places": [] }), &all),
    ] {
        assert_eq!(App::kept(&jobs, prefs.clone()).await?, expected, "{prefs}");
    }
    Ok(())
}

#[tokio::test]
async fn r5_10_a_scan_keeps_the_workplaces_the_job_types_and_the_pay_the_user_wants() -> Outcome {
    let paying = |amounts: &str| {
        let range = format!(
            "<div class=\"title\">Pay</div><div class=\"pay-range\"><span>{amounts}</span></div>"
        );
        json!({ "content": format!("{DUTIES}{range}") })
    };
    let hired =
        |named: &str| json!({ "metadata": [{ "name": "Employment Type", "value": named }] });
    let jobs = [
        at("remote one", "Remote"),
        at("hybrid one", "Hybrid, Pune"),
        at("silent one", "Pune"),
        job("contract one", hired("Contract")),
        job("full-time one", hired("Full-time")),
        job("low one", paying("$50,000 - $60,000 USD")),
        job("high one", paying("$150,000 - $190,000 USD")),
    ];
    assert_eq!(
        App::kept(&jobs[..3], json!({ "workplaces": ["remote"] })).await?,
        ["remote one", "silent one"]
    );
    assert_eq!(
        App::kept(&jobs[2..5], json!({ "job_types": ["full_time"] })).await?,
        ["silent one", "full-time one"]
    );
    let floor = json!({ "pay_floor": { "amount": 100_000, "currency": "USD" } });
    assert_eq!(
        App::kept(&jobs[4..], floor).await?,
        ["full-time one", "high one"]
    );
    let rupees = json!({ "pay_floor": { "amount": 9_000_000, "currency": "INR" } });
    assert_eq!(
        App::kept(&jobs[5..], rupees).await?,
        ["low one", "high one"]
    );
    Ok(())
}

#[tokio::test]
async fn r5_11_a_scan_skips_old_jobs_and_the_companies_and_words_the_user_named() -> Outcome {
    let jobs = [
        job("new one", json!({})),
        job(
            "old one",
            json!({ "first_published": "2026-11-01T00:00:00Z" }),
        ),
        job("elsewhere one", json!({ "company_name": "Initech Group" })),
        job(
            "cleared one",
            json!({ "content": format!("{DUTIES} You hold a security clearance.") }),
        ),
    ];
    let prefs = json!({
        "freshness_days": 14,
        "exclude_companies": ["initech"],
        "exclude_keywords": ["security clearance"],
    });
    assert_eq!(App::kept(&jobs, prefs).await?, ["new one"]);
    Ok(())
}

impl App {
    /// The app after a scan of a backend engineer in Pune, a data scientist in Berlin and a baker, with
    /// both engineers wanted.
    async fn searched() -> Result<Self, Box<dyn std::error::Error>> {
        let boards = Boards::default();
        let jobs = [
            at("Backend Engineer", "Pune, India"),
            at("Data Scientist", "Berlin, Germany"),
            at("Baker", "Pune, India"),
        ];
        boards.list(GREENHOUSE_API, &jobs);
        let app = Self::open(boards).await?;
        app.follow(&[GREENHOUSE]).await?;
        let titles = json!({ "titles": ["Backend Engineer", "Data Scientist"] });
        app.call("prefs.save", titles).await?;
        app.scan().await?;
        Ok(app)
    }

    /// The titles of the list, sorted, then what each job outside it misses.
    async fn split(&self) -> Result<(Vec<String>, Vec<String>), Box<dyn std::error::Error>> {
        let mut listed = self.titles(json!({})).await?;
        listed.sort();
        let left_out = self.jobs(json!({ "tab": "left_out" })).await?;
        let mut missed: Vec<String> = left_out
            .iter()
            .map(|job| format!("{} {}", job["title"], job["misses"]).replace('"', ""))
            .collect();
        missed.sort();
        let counts = self.call("jobs.list", json!({})).await?;
        assert_eq!(counts["counts"]["all"], listed.len());
        assert_eq!(counts["counts"]["left_out"], missed.len());
        assert_eq!(counts["unfiltered"], listed.len());
        assert_eq!(
            counts["to_score"].as_array().map(Vec::len),
            Some(listed.len())
        );
        let left_out = self.call("jobs.list", json!({ "tab": "left_out" }));
        assert_eq!(
            left_out.await?["to_score"],
            json!([]),
            "a score costs money"
        );
        Ok((listed, missed))
    }
}

const PUNE: (u32, &str) = (1_259_229, "Pune");
const BERLIN: (u32, &str) = (2_950_159, "Berlin");

fn city((id, label): (u32, &str)) -> Value {
    json!({ "geonames_id": id, "label": label, "kind": "city" })
}

#[tokio::test]
async fn r5_10_a_job_that_the_new_search_misses_leaves_the_list_and_comes_back_with_it() -> Outcome
{
    let app = App::searched().await?;
    let (backend, data) = ("Backend Engineer", "Data Scientist");
    for (change, listed, missed) in [
        (json!({}), vec![backend, data], vec![]),
        (
            json!({ "titles": [data] }),
            vec![data],
            vec!["Backend Engineer title"],
        ),
        (
            json!({ "places": [city(PUNE)] }),
            vec![],
            vec!["Backend Engineer title", "Data Scientist place"],
        ),
        (
            json!({ "titles": [backend, data] }),
            vec![backend],
            vec!["Data Scientist place"],
        ),
        (
            json!({ "places": [city(BERLIN)] }),
            vec![data],
            vec!["Backend Engineer place"],
        ),
        (
            json!({ "places": [], "exclude_companies": ["Acme"] }),
            vec![],
            vec!["Backend Engineer company", "Data Scientist company"],
        ),
        (
            json!({ "exclude_companies": [], "exclude_keywords": ["billing service"] }),
            vec![],
            vec!["Backend Engineer keyword", "Data Scientist keyword"],
        ),
        (
            json!({ "exclude_keywords": [] }),
            vec![backend, data],
            vec![],
        ),
    ] {
        app.call("prefs.save", change.clone()).await?;
        let split = app.split().await?;
        assert_eq!(split.0, listed, "{change}");
        assert_eq!(split.1, missed, "{change}");
    }
    Ok(())
}

#[tokio::test]
async fn r5_10_a_closed_job_that_the_new_search_misses_stays_in_its_own_tab() -> Outcome {
    let app = App::searched().await?;
    app.boards
        .list(GREENHOUSE_API, &[at("Backend Engineer", "Pune, India")]);
    app.seam.move_wall(1);
    app.scan().await?;
    app.call("prefs.save", json!({ "titles": ["Backend Engineer"] }))
        .await?;
    let list = app.call("jobs.list", json!({ "tab": "closed" })).await?;
    let counts = json!({ "all": 1, "new": 0, "closed": 1, "trashed": 0, "left_out": 0 });
    assert_eq!(list["counts"], counts);
    assert_eq!(list["jobs"][0]["title"], "Data Scientist");
    assert_eq!(list["jobs"][0]["misses"], "title");
    assert_eq!(app.jobs(json!({ "tab": "left_out" })).await?.len(), 0);
    Ok(())
}

#[tokio::test]
async fn r5_10_until_the_user_picks_a_place_a_new_country_moves_the_list_too() -> Outcome {
    let app = App::searched().await?;
    let (india, germany) = (json!({ "country": "IN" }), json!({ "country": "DE" }));
    app.call("settings.update", india.clone()).await?;
    assert_eq!(app.split().await?.0, ["Backend Engineer"]);
    app.call("settings.update", germany).await?;
    assert_eq!(app.split().await?.0, ["Data Scientist"]);
    app.call("prefs.save", json!({ "places": [city(BERLIN)] }))
        .await?;
    app.call("settings.update", india).await?;
    assert_eq!(app.split().await?.0, ["Data Scientist"]);
    Ok(())
}

#[tokio::test]
async fn r5_10_a_search_change_leaves_applications_the_trash_and_logged_jobs_alone() -> Outcome {
    let app = App::searched().await?;
    let jobs = app.jobs(json!({})).await?;
    for job in &jobs {
        let whole = app.call("jobs.get", json!({ "id": job["id"] })).await?;
        if job["title"] == "Backend Engineer" {
            let sent = json!({ "title": "Backend Engineer", "company": "Acme", "stage": "applied",
                "applied_at": NOW, "url": whole["url"] });
            app.call("applications.add_manual", sent).await?;
        } else {
            app.call("jobs.trash", json!({ "id": job["id"] })).await?;
        }
    }
    app.call("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    let list = app.call("jobs.list", json!({ "tab": "trashed" })).await?;
    let counts = json!({ "all": 0, "new": 0, "closed": 0, "trashed": 1, "left_out": 0 });
    assert_eq!(list["counts"], counts);
    assert_eq!(list["jobs"][0]["title"], "Data Scientist");
    let tracked = app.call("applications.list", json!({})).await?;
    let cards = tracked["applications"]
        .as_array()
        .ok_or("no applications")?;
    assert_eq!(cards.len(), 1);
    Ok(())
}

#[tokio::test]
async fn r5_10_a_job_that_its_board_renamed_or_moved_leaves_the_list_at_the_end_of_the_scan()
-> Outcome {
    let app = App::searched().await?;
    app.call(
        "prefs.save",
        json!({ "places": [city(PUNE), city(BERLIN)] }),
    )
    .await?;
    let mut renamed = at("Backend Engineer", "Pune, India");
    renamed["title"] = json!("Pastry Chef");
    let moved = at("Data Scientist", "Sydney, Australia");
    app.boards.list(GREENHOUSE_API, &[renamed, moved]);
    app.scan().await?;
    let missed = ["Data Scientist place", "Pastry Chef title"];
    assert_eq!(
        app.split().await?,
        (vec![], missed.map(str::to_owned).to_vec())
    );
    Ok(())
}

#[tokio::test]
async fn r5_10_the_app_knows_when_the_last_scan_looked_for_another_search() -> Outcome {
    let app = App::searched().await?;
    let is_old = async |app: &App| -> Result<Value, Box<dyn std::error::Error>> {
        let sources = app.call("sources.list", json!({})).await?;
        Ok(sources["last_scan"]["is_search_old"].clone())
    };
    assert_eq!(is_old(&app).await?, false);
    for change in [
        json!({ "titles": ["Baker"] }),
        json!({ "places": [city(PUNE)] }),
    ] {
        app.call("prefs.save", change.clone()).await?;
        assert_eq!(is_old(&app).await?, true, "{change}");
        app.scan().await?;
        assert_eq!(is_old(&app).await?, false, "{change}");
    }
    assert_eq!(app.titles(json!({})).await?, ["Baker"]);
    Ok(())
}

#[tokio::test]
async fn r5_10_the_page_of_a_job_the_user_does_not_want_is_never_read() -> Outcome {
    let boards = Boards::default();
    let listed = |id: &str, title: &str| {
        json!({
            "id": id,
            "jobOpeningName": title,
            "location": { "city": "Pune", "state": null },
            "locationType": "0",
        })
    };
    let list = json!({ "result": [listed("7", "Pilot"), listed("8", "Baker"), listed("9", "Pilot in Texas")] });
    boards.set(BAMBOO_API, Page::Text(list.to_string()));
    for (id, country) in [("7", "India"), ("9", "United States")] {
        let whole = json!({ "result": { "jobOpening": {
            "description": DUTIES,
            "location": { "city": null, "state": null, "addressCountry": country },
        } } });
        let page = format!("acme.bamboohr.com/careers/{id}/detail");
        boards.set(&page, Page::Text(whole.to_string()));
    }
    let app = App::open(boards).await?;
    app.follow(&[BAMBOO]).await?;
    let pune = json!({ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" });
    app.call(
        "prefs.save",
        json!({ "titles": ["Pilot"], "places": [pune] }),
    )
    .await?;
    app.scan().await?;
    assert_eq!(app.titles(json!({})).await?, ["Pilot"]);
    let paths = app.server.paths();
    assert!(
        !paths.iter().any(|path| path.contains("/careers/8/")),
        "{paths:?}"
    );
    let read = &app.followed().await?[0]["last_read"];
    assert_eq!((&read["jobs"], &read["not_wanted"]), (&json!(3), &json!(2)));
    Ok(())
}

#[tokio::test]
async fn r5_10_each_board_counts_what_it_left_out() -> Outcome {
    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &[job("Baker", json!({}))]);
    let pilot = super::lever_job("1", "Pilot", "Pune", NOW);
    boards.list(LEVER_API, &[pilot]);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, LEVER]).await?;
    app.call("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    app.scan().await?;
    let followed = app.followed().await?;
    let left_out: Vec<_> = followed
        .iter()
        .map(|source| &source["last_read"]["not_wanted"])
        .collect();
    assert_eq!(left_out, [&json!(1), &json!(0)]);
    Ok(())
}

#[tokio::test]
async fn r5_10_an_old_job_that_is_left_out_is_not_folded_away_in_its_tab() -> Outcome {
    let boards = Boards::default();
    let old = json!({ "first_published": "2026-11-01T00:00:00Z" });
    boards.list(GREENHOUSE_API, &[job("Baker", old)]);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let older = async |tab: &str| -> Result<_, Box<dyn std::error::Error>> {
        let list = app.call("jobs.list", json!({ "tab": tab })).await?;
        Ok((list["older"].clone(), list["jobs"][0]["is_older"].clone()))
    };
    assert_eq!(
        older("all").await?,
        (json!(0), json!(true)),
        "a tab with only older jobs has no fold"
    );
    app.call("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    assert_eq!(older("left_out").await?, (json!(0), json!(false)));
    Ok(())
}

#[tokio::test]
async fn r5_11_a_new_pay_floor_leaves_out_the_stored_jobs_that_pay_less() -> Outcome {
    let boards = Boards::default();
    let paying = |title: &str, amounts: &str| {
        let range = format!(
            "<div class=\"title\">Pay</div><div class=\"pay-range\"><span>{amounts}</span></div>"
        );
        job(title, json!({ "content": format!("{DUTIES}{range}") }))
    };
    let jobs = [
        paying("Baker", "$50,000 - $60,000 USD"),
        paying("Pilot", "$90,000 - $190,000 USD"),
        job("Writer", json!({})),
    ];
    boards.list(GREENHOUSE_API, &jobs);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    for (currency, listed, missed) in [
        ("USD", vec!["Pilot", "Writer"], vec!["Baker pay"]),
        ("EUR", vec!["Baker", "Pilot", "Writer"], vec![]),
    ] {
        let floor = json!({ "pay_floor": { "amount": 100_000, "currency": currency } });
        app.call("prefs.save", floor).await?;
        let split = app.split().await?;
        assert_eq!(split.0, listed, "{currency}");
        assert_eq!(split.1, missed, "{currency}");
    }
    Ok(())
}

#[tokio::test]
async fn r2_2_the_jobs_and_the_last_scan_of_an_older_version_open_in_this_one() -> Outcome {
    let boards = Boards::default();
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..19])?;
    let result = json!({ "boards": [{
        "url": GREENHOUSE, "source": "greenhouse", "fetched": 1, "inserted": 1, "seen_again": 0,
        "waiting": 0, "dropped": [], "closed": 0, "failure": null,
    }] });
    old.write(move |db| {
        db.execute(
            "INSERT INTO operations (id, kind, state, requested_by, result, created_at, finished_at)
                VALUES ('old', 'scan', 'succeeded', 'user', ?1, ?2, ?2)",
            (result.to_string(), NOW),
        )?;
        db.execute(
            "INSERT INTO jobs (id, canonical_url, title, description, search_text, source, origin,
                    ingested_at, feed_since)
                VALUES ('kept', 'https://acme.example/1', 'Baker', 'You run Kafka.', 'baker acme',
                    'greenhouse', 'scan', ?1, ?1)",
            [NOW],
        )?;
        Ok(())
    })
    .await?;
    old.close()?;
    let server = boards.serve().await?;
    let app = App::on(folder, boards, server, NOW).await?;
    let last_scan = app.call("sources.list", json!({})).await?["last_scan"].clone();
    assert_eq!(last_scan["read_none"], false);
    assert_eq!(last_scan["unread"], json!([]));
    for search in ["", "kafka", "bak"] {
        let titles = app.titles(json!({ "search": search })).await?;
        assert_eq!(titles, ["Baker"], "{search}");
    }
    Ok(())
}

#[tokio::test]
async fn a_search_finds_a_raised_or_a_lowered_digit_in_a_job_that_an_older_version_stored()
-> Outcome {
    let boards = Boards::default();
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..25])?;
    old.write(|db| {
        db.execute_batch(
            "INSERT INTO jobs (id, canonical_url, title, description, search_text, source, origin,
                    ingested_at, feed_since)
                VALUES ('kept', 'https://acme.example/1', 'Baker', 'A shop of 90 m² in Pune.', 'baker acme',
                    'greenhouse', 'scan', 1, 1),
                ('lowered', 'https://acme.example/2', 'Chemist', 'You measure CO₂ in Pune.', 'chemist acme',
                    'greenhouse', 'scan', 1, 1);
            DELETE FROM job_split_text;
            INSERT INTO job_split_text (rowid, words) VALUES
                (1, 'A shop of 90 m ²  in Pune. m²'), (2, 'You measure CO ₂  in Pune. CO₂');",
        )?;
        Ok(())
    })
    .await?;
    old.close()?;
    let server = boards.serve().await?;
    let app = App::on(folder, boards, server, NOW).await?;
    for (search, title) in [
        ("m²", "Baker"),
        ("m2", "Baker"),
        ("shop m²", "Baker"),
        ("co₂", "Chemist"),
        ("co2", "Chemist"),
        ("measure co₂", "Chemist"),
    ] {
        let titles = app.titles(json!({ "search": search })).await?;
        assert_eq!(titles, [title], "{search}");
    }
    Ok(())
}
