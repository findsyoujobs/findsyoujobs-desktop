use serde_json::{Value, json};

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

#[tokio::test]
async fn r5_10_new_preferences_apply_to_the_next_scan_and_the_jobs_the_app_has_stay() -> Outcome {
    let boards = Boards::default();
    let jobs = [
        job("Backend Engineer", json!({})),
        job("Data Scientist", json!({})),
    ];
    boards.list(GREENHOUSE_API, &jobs);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.call("prefs.save", json!({ "titles": ["Backend Engineer"] }))
        .await?;
    app.scan().await?;
    assert_eq!(app.titles(json!({})).await?, ["Backend Engineer"]);

    app.call("prefs.save", json!({ "titles": ["Data Scientist"] }))
        .await?;
    app.scan().await?;
    let mut titles = app.titles(json!({})).await?;
    titles.sort();
    assert_eq!(titles, ["Backend Engineer", "Data Scientist"]);
    let read = &app.followed().await?[0]["last_read"];
    assert_eq!((&read["jobs"], &read["not_wanted"]), (&json!(2), &json!(0)));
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
