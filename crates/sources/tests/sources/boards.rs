use std::collections::HashMap;
use std::error::Error;
use std::time::Duration;

use findsyoujobs_sources::board::{Board, Listing};
use findsyoujobs_sources::http::{Http, SourceError};
use findsyoujobs_sources::posting::{JobType, Posting, Workplace};
use findsyoujobs_sources::salary::Salary;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::server::{Server, ok, reply};
use crate::{Checked, within};

pub const HOSTS: &[&str] = &[
    "boards-api.greenhouse.io",
    "api.lever.co",
    "api.eu.lever.co",
    "jobs.lever.co",
    "api.ashbyhq.com",
    "jobs.ashbyhq.com",
    "nvidia.wd5.myworkdayjobs.com",
    "api.smartrecruiters.com",
    "jobs.smartrecruiters.com",
    "apply.workable.com",
    "thelabnyc.bamboohr.com",
    "budibase.bamboohr.com",
    "www.bamboohr.com",
    "aimpoint-digital.breezy.hr",
    "ommax.jobs.personio.de",
    "causalens.recruitee.com",
    "graviteetopcoltd.teamtailor.com",
    "remoteok.com",
    "remotive.com",
    "www.arbeitnow.com",
    "hn.algolia.com",
    "weworkremotely.com",
    "jobicy.com",
    "landing.jobs",
];

pub fn fixture(name: &str) -> Result<String, std::io::Error> {
    std::fs::read_to_string(format!(
        "{}/../../fixtures/sources/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
}

pub struct Site {
    pub server: Server,
    pub http: Http,
}

/// Serves each body at its host and path over HTTPS, and a 404 everywhere else.
pub async fn site(pages: &[(&str, String)]) -> Result<Site, Box<dyn Error>> {
    let pages: HashMap<String, String> = pages
        .iter()
        .map(|(address, body)| (address.to_string(), body.clone()))
        .collect();
    let server = Server::tls(HOSTS, move |request| {
        match pages.get(&format!("{}{}", request.host, request.path)) {
            Some(body) => ok(body),
            None => reply(404, &[], b"not here"),
        }
    })
    .await?;
    let http = server.http()?;
    Ok(Site { server, http })
}

pub type Read = Result<Listing, SourceError>;

/// Reads a board, and fails a read that never ends, such as one that asks for the same page again and again.
pub async fn list(board: &str, http: &Http) -> Result<Read, Box<dyn Error>> {
    let board = Board::find(board)?;
    Ok(within(Duration::from_secs(15), board.list(http)).await?)
}

async fn whole_board(
    url: &str,
    api: &str,
    fixture_name: &str,
) -> Result<Vec<(Posting, String)>, Box<dyn Error>> {
    let site = site(&[(api, fixture(fixture_name)?)]).await?;
    let listing = list(url, &site.http).await??;
    assert_eq!(listing.rejected, []);
    assert!(listing.is_complete(), "{:?}", listing.stopped_by);
    assert_eq!(site.server.connections(), 1);
    Ok(listing
        .postings
        .into_iter()
        .map(|posting| {
            let description = posting.description.clone();
            (
                Posting {
                    description: String::new(),
                    ..posting
                },
                description,
            )
        })
        .collect())
}

pub fn at(text: &str) -> Option<i64> {
    OffsetDateTime::parse(text, &Rfc3339)
        .ok()
        .map(|moment| moment.unix_timestamp() * 1000)
}

pub fn pay(min: i64, max: i64, currency: &str) -> Option<Salary> {
    Some(Salary {
        min: Some(min),
        max: Some(max),
        currency: Some(currency.to_string()),
    })
}

pub fn assert_reads(description: &str, start: &str, inside: &[&str]) {
    assert!(
        description.starts_with(start),
        "{}",
        description.chars().take(200).collect::<String>()
    );
    for words in inside {
        assert!(description.contains(words), "no {words:?} in {description}");
    }
    for left_over in ["<p", "<li", "</", "&amp;", "&nbsp;", "&lt;", "\u{a0}"] {
        assert!(
            !description.contains(left_over),
            "{left_over:?} is left in {description}"
        );
    }
}

#[tokio::test]
async fn greenhouse() -> Checked {
    let jobs = whole_board(
        "https://job-boards.greenhouse.io/anthropic",
        "boards-api.greenhouse.io/v1/boards/anthropic/jobs?content=true",
        "greenhouse.json",
    )
    .await?;
    let job = |id: &str,
               title: &str,
               location: &str,
               workplace,
               date: &str,
               posted: &str,
               pay_text: &str,
               salary| Posting {
        url: Some(format!(
            "https://job-boards.greenhouse.io/anthropic/jobs/{id}"
        )),
        title: title.to_string(),
        company: "Anthropic".to_string(),
        location_text: location.to_string(),
        workplace,
        posted_at: at(date),
        posted_text: posted.to_string(),
        salary_text: pay_text.to_string(),
        salary,
        source: "greenhouse",
        board_url: Some("https://boards.greenhouse.io/anthropic".to_string()),
        ..Posting::default()
    };
    let listed: Vec<Posting> = jobs.iter().map(|(posting, _)| posting.clone()).collect();
    assert_eq!(
        listed,
        [
            job(
                "5302966008",
                "Forward Deployed Engineer",
                "New York City, NY; San Francisco, CA; Seattle, WA",
                Workplace::Onsite,
                "2026-08-12T20:21:16Z",
                "2026-08-12T16:21:16-04:00",
                "Annual Salary: $280,000—$320,000 USD",
                pay(280_000, 320_000, "USD"),
            ),
            job(
                "5423029008",
                "Forward Deployed Engineer",
                "London, UK",
                Workplace::Onsite,
                "2026-09-14T09:07:58Z",
                "2026-09-14T05:07:58-04:00",
                "Annual Salary: £225,000—£255,000 GBP",
                pay(225_000, 255_000, "GBP"),
            ),
            job(
                "5489564008",
                "Corporate Network Engineer",
                "Remote-Friendly (Travel Required) | San Francisco, CA",
                Workplace::Remote,
                "2026-11-20T01:57:48Z",
                "2026-11-19T20:57:48-05:00",
                "Annual Salary: $325,000—$400,000 USD",
                pay(325_000, 400_000, "USD"),
            ),
        ]
    );
    for (_, description) in &jobs {
        assert_reads(
            description,
            "About Anthropic\nAnthropic’s mission is to create reliable",
            &["\n- "],
        );
    }
    Ok(())
}

#[tokio::test]
async fn lever() -> Checked {
    let api = "api.lever.co/v0/postings/palantir?mode=json";
    let jobs = whole_board("https://jobs.lever.co/palantir", api, "lever.json").await?;
    let job = |id: &str, title: &str, location: &str, workplace, posted_at| Posting {
        url: Some(format!("https://jobs.lever.co/palantir/{id}")),
        title: title.to_string(),
        company: "palantir".to_string(),
        location_text: location.to_string(),
        workplace,
        posted_at: Some(posted_at),
        job_types: vec![JobType::FullTime],
        source: "lever",
        board_url: Some("https://jobs.lever.co/palantir".to_string()),
        ..Posting::default()
    };
    let listed: Vec<Posting> = jobs.iter().map(|(posting, _)| posting.clone()).collect();
    let (ai, software) = (
        "Forward Deployed AI Engineer",
        "Forward Deployed Software Engineer",
    );
    assert_eq!(
        listed,
        [
            job(
                "636fc05c-d348-4a06-be51-597cb9e07488",
                ai,
                "New York, NY",
                Workplace::Hybrid,
                1_711_140_275_560
            ),
            job(
                "ff1029bd-bb6d-4d78-a03e-5f9744d0b798",
                ai,
                "London, United Kingdom",
                Workplace::Hybrid,
                1_715_265_181_644
            ),
            job(
                "a8eb96f4-e39b-4c0f-b42e-610165b88f34",
                software,
                "Munich, Germany",
                Workplace::Onsite,
                1_613_173_160_732
            ),
        ]
    );
    assert_reads(
        &jobs[0].1,
        "A World-Changing Company\n",
        &[
            "\nWhat We Require\n- ",
            "- Past experience building solutions with LLMs and a deep understanding of overall Gen AI landscape.",
            "\nSalary\n",
            "$135,000 - $200,000/year",
        ],
    );
    Ok(())
}

#[tokio::test]
async fn lever_with_pay_and_more_places() -> Checked {
    let api = "api.lever.co/v0/postings/zoox?mode=json";
    let jobs = whole_board(
        "https://jobs.lever.co/zoox/2347453a-f11f-4dc2-ad14-572bc1f6247f/apply",
        api,
        "lever-pay.json",
    )
    .await?;
    let (engineer, description) = &jobs[0];
    assert_eq!(
        engineer.title,
        "Machine Learning Engineer - 3D Sensor Simulation"
    );
    assert_eq!(engineer.location_text, "Foster City, CA; Seattle, WA");
    assert_eq!(engineer.salary_text, "189000 to 283000 USD per-year-salary");
    assert_eq!(engineer.salary, pay(189_000, 283_000, "USD"));
    assert_reads(
        description,
        "The Zoox 3D Sensor Simulation team’s work is at the core",
        &[
            "\nQualifications:\n- ",
            "\nBase Salary Range\n",
            "\nAbout Zoox\n",
            "reach out to redacted@example.com",
        ],
    );
    let (intern, _) = &jobs[1];
    assert_eq!(
        (intern.salary_text.as_str(), intern.salary.clone()),
        ("", None)
    );
    Ok(())
}

#[tokio::test]
async fn a_board_whose_jobs_name_no_company_has_the_name_in_the_title_of_its_page() -> Checked {
    let titled = |title: &str| format!("<html><head><title>{title}</title></head></html>");
    let site = site(&[
        ("jobs.lever.co/dnb", titled("Dun &amp; Bradstreet")),
        ("jobs.ashbyhq.com/openai", titled("OpenAI Jobs")),
        ("jobs.lever.co/gohighlevel", titled(" ")),
        ("jobs.ashbyhq.com/bare", "<html></html>".to_string()),
    ])
    .await?;
    let http = &site.http;
    let name = |link: &'static str| async move { Board::find(link)?.company(http).await };
    let named = |name: &str| Ok(Some(name.to_string()));
    assert_eq!(
        name("https://jobs.lever.co/dnb/123").await,
        named("Dun & Bradstreet")
    );
    assert_eq!(
        name("https://jobs.ashbyhq.com/openai").await,
        named("OpenAI")
    );
    for nameless in [
        "https://jobs.lever.co/gohighlevel",
        "https://jobs.ashbyhq.com/bare",
        "https://jobs.lever.co/veeva",
    ] {
        assert_eq!(name(nameless).await, Ok(None), "{nameless}");
    }
    let asked = site.server.paths().len();
    assert_eq!(
        name("https://boards.greenhouse.io/acme").await,
        Ok(None),
        "each job of this board names its company"
    );
    assert_eq!(site.server.paths().len(), asked);
    Ok(())
}

#[tokio::test]
async fn ashby() -> Checked {
    let api = "api.ashbyhq.com/posting-api/job-board/langchain?includeCompensation=true";
    let jobs = whole_board("https://jobs.ashbyhq.com/langchain", api, "ashby.json").await?;
    let job =
        |id: &str, title: &str, location: &str, workplace, posted: &str, pay_text: &str, salary| {
            Posting {
                url: Some(format!("https://jobs.ashbyhq.com/langchain/{id}")),
                title: title.to_string(),
                company: "langchain".to_string(),
                location_text: location.to_string(),
                workplace,
                posted_at: at(posted)
                    .map(|moment| moment + posted[20..23].parse::<i64>().unwrap_or_default()),
                posted_text: posted.to_string(),
                salary_text: pay_text.to_string(),
                salary,
                job_types: vec![JobType::FullTime],
                source: "ashby",
                board_url: Some("https://jobs.ashbyhq.com/langchain".to_string()),
                ..Posting::default()
            }
        };
    let listed: Vec<Posting> = jobs.iter().map(|(posting, _)| posting.clone()).collect();
    assert_eq!(
        listed,
        [
            job(
                "38947013-3d0c-4257-aa58-ab8fe247ea3e",
                "Deployed Engineer (Chicago)",
                "Chicago, IL",
                Workplace::Hybrid,
                "2026-08-05T23:14:24.155+00:00",
                "$200K - $300K",
                pay(200_000, 300_000, "USD"),
            ),
            job(
                "5f5f8239-603c-47ca-a1ee-5a7ed34b502d",
                "Deployed Engineer (UK)",
                "London",
                Workplace::Onsite,
                "2026-01-18T03:56:54.526+00:00",
                "",
                None,
            ),
            job(
                "60d3bd4f-e80f-45fb-9801-725d8b681d54",
                "Deployed Engineer (Seattle)",
                "Seattle, WA",
                Workplace::Unknown,
                "2026-06-04T22:45:21.880+00:00",
                "$165K - $380K",
                pay(165_000, 380_000, "USD"),
            ),
            job(
                "0a5dd30c-6da1-4095-bd96-b16f27eeb333",
                "Deployed Architect, Professional Services (Remote)",
                "Los Angeles, CA; Salt Lake City, UT; Seattle, WA; Denver, CO",
                Workplace::Remote,
                "2026-10-09T22:09:15.311+00:00",
                "$170K - $270K",
                pay(170_000, 270_000, "USD"),
            ),
        ]
    );
    for (_, description) in &jobs {
        assert_reads(
            description,
            "About Us\nAt LangChain, our mission is to enable every company",
            &[],
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_place_text_that_names_no_place_gets_the_one_that_the_board_states_beside_it() -> Checked
{
    let address = |city: Option<&str>, country: &str| {
        let address = serde_json::json!({ "addressLocality": city, "addressCountry": country });
        serde_json::json!({ "postalAddress": address })
    };
    let mut ashby: serde_json::Value = serde_json::from_str(&fixture("ashby.json")?)?;
    for (at, (location, address)) in [
        ("HQ", address(Some("Mountain View"), "United States")),
        ("Remote", address(None, "United States")),
        ("Global", address(None, "United States")),
        ("Remote", serde_json::Value::Null),
    ]
    .into_iter()
    .enumerate()
    {
        ashby["jobs"][at]["location"] = location.into();
        ashby["jobs"][at]["address"] = address;
        ashby["jobs"][at]["secondaryLocations"] = serde_json::json!([]);
    }
    let mut lever: serde_json::Value = serde_json::from_str(&fixture("lever.json")?)?;
    for (at, (location, country)) in [
        ("Remote", serde_json::json!("US")),
        ("Remote; Canada", serde_json::json!("US")),
        ("Anywhere", serde_json::json!("US")),
    ]
    .into_iter()
    .enumerate()
    {
        lever[at]["categories"]["allLocations"] = serde_json::json!([location]);
        lever[at]["country"] = country;
    }
    for (board, api, page, reads) in [
        (
            "https://jobs.ashbyhq.com/langchain",
            "api.ashbyhq.com/posting-api/job-board/langchain?includeCompensation=true",
            ashby,
            vec![
                "HQ, Mountain View, United States",
                "Remote, United States",
                "Global",
                "Remote",
            ],
        ),
        (
            "https://jobs.lever.co/palantir",
            "api.lever.co/v0/postings/palantir?mode=json",
            lever,
            vec!["Remote, US", "Remote; Canada", "Anywhere"],
        ),
    ] {
        let site = site(&[(api, page.to_string())]).await?;
        let listing = list(board, &site.http).await??;
        let places = listing.postings.iter();
        let places: Vec<&str> = places.map(|posting| &*posting.location_text).collect();
        assert_eq!(places, reads);
    }
    Ok(())
}

/// A list says "2 Locations" and not which, or it says nothing of the places. The link names the first one, and it is no
/// proof that the job has no other.
#[tokio::test]
async fn a_workday_job_whose_list_names_no_place_gets_the_one_in_its_link_and_a_word_of_others()
-> Checked {
    let api = "nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/jobs/jobs";
    for (link, listed, reads) in [
        (
            "McLean-VA/Pilot_1",
            Some("2 Locations"),
            "McLean VA; 2 Locations",
        ),
        (
            "San-Francisco--CA/Pilot_1",
            Some("12 Locations"),
            "San Francisco, CA; 12 Locations",
        ),
        (
            "California---San-Jose/Pilot_1",
            Some("3 Locations"),
            "California - San Jose; 3 Locations",
        ),
        (
            "SGP_Killiney/Pilot_1",
            Some("2 Locations"),
            "SGP Killiney; 2 Locations",
        ),
        (
            "Switzerland-Zug-Zug/Pilot_1",
            None,
            "Switzerland Zug Zug; possibly more locations",
        ),
        ("Pune/Pilot_1", Some(" "), "Pune; possibly more locations"),
        ("Pune/Pilot_1", Some("Berlin, Germany"), "Berlin, Germany"),
        ("Pune/Pilot_1", Some("Two Locations"), "Two Locations"),
        ("Pilot_1", Some("2 Locations"), ""),
        ("Pilot_1", None, ""),
    ] {
        let job = serde_json::json!({
            "title": "Pilot",
            "externalPath": format!("/job/{link}"),
            "locationsText": listed,
        });
        let list = serde_json::json!({ "total": 1, "jobPostings": [job] });
        let site = site(&[(api, list.to_string())]).await?;
        let board = Board::find("https://nvidia.wd5.myworkdayjobs.com/jobs")?;
        let listing = board.list(&site.http).await?;
        let places: Vec<_> = listing
            .postings
            .iter()
            .map(|job| &job.location_text)
            .collect();
        assert_eq!(places, [reads], "{link} {listed:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_workday_place_gets_the_country_that_the_page_states_beside_it() -> Checked {
    let board = "https://nvidia.wd5.myworkdayjobs.com/jobs";
    let api = "nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/jobs/job/1";
    let gb = "United Kingdom";
    let us = "United States of America";
    for (location, more, country, reads) in [
        (
            Some("Farringdon"),
            vec![],
            Some(gb),
            "Farringdon, United Kingdom",
        ),
        (
            Some("McLean, VA"),
            vec!["Richmond, VA"],
            Some(us),
            "McLean, VA, United States of America; Richmond, VA",
        ),
        (Some("Remote"), vec![], Some("India"), "Remote, India"),
        (Some("India - Pune"), vec![], Some("India"), "India - Pune"),
        (Some("Penang"), vec![], None, "Penang"),
        (None, vec![], Some(gb), gb),
        (None, vec![], None, ""),
    ] {
        let mut page: serde_json::Value = serde_json::from_str(&fixture("workday-detail.json")?)?;
        let info = &mut page["jobPostingInfo"];
        info["location"] = serde_json::json!(location);
        info["additionalLocations"] = serde_json::json!(more);
        info["country"] = match country {
            Some(name) => serde_json::json!({ "descriptor": name }),
            None => serde_json::Value::Null,
        };
        let site = site(&[(api, page.to_string())]).await?;
        let listed = Posting {
            url: Some(format!("{board}/job/1")),
            ..Posting::default()
        };
        let whole = Board::find(board)?.detail(listed, &site.http).await?;
        assert_eq!(whole.location_text, reads, "{location:?} {country:?}");
    }
    Ok(())
}

#[tokio::test]
async fn workday_and_its_detail() -> Checked {
    let job = "/NVIDIAExternalCareerSite/job/Israel-Tel-Aviv/Senior-AI-Networking-Software-Engineer_JR2032317";
    let site = site(&[
        (
            "nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/NVIDIAExternalCareerSite/jobs",
            fixture("workday.json")?,
        ),
        (
            &format!("nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia{job}"),
            fixture("workday-detail.json")?,
        ),
    ])
    .await?;
    let board = Board::find(&format!("https://nvidia.wd5.myworkdayjobs.com/en-US{job}"))?;
    let listing = list(&board.url, &site.http).await??;
    assert!(listing.is_complete(), "{listing:?}");
    let asked = &site.server.seen()[0];
    assert_eq!(asked.method, "POST");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&asked.body)?,
        serde_json::json!({"limit": 20, "offset": 0, "searchText": "", "appliedFacets": {}})
    );
    let listed = Posting {
        url: Some(format!("https://nvidia.wd5.myworkdayjobs.com{job}")),
        title: "Senior AI Networking Software Engineer".to_string(),
        company: "nvidia".to_string(),
        location_text: "Israel Tel Aviv; 2 Locations".to_string(),
        posted_text: "Posted Today".to_string(),
        source: "workday",
        board_url: Some(
            "https://nvidia.wd5.myworkdayjobs.com/NVIDIAExternalCareerSite".to_string(),
        ),
        ..Posting::default()
    };
    assert_eq!(listing.postings[0], listed);
    let places: Vec<&str> = listing
        .postings
        .iter()
        .map(|posting| posting.location_text.as_str())
        .collect();
    assert_eq!(
        places,
        [
            "Israel Tel Aviv; 2 Locations",
            "Israel, Yokneam",
            "US, CA, Santa Clara"
        ]
    );

    let whole = board.detail(listed.clone(), &site.http).await?;
    assert_reads(
        &whole.description,
        "Our Network Codesign & Benchmarking R&D Group is looking to hire",
        &["\nWhat you'll be doing:\n"],
    );
    let expected = Posting {
        description: whole.description.clone(),
        location_text: "Israel, Tel Aviv; Israel, Raanana".to_string(),
        posted_at: at("2026-12-23T00:00:00Z"),
        job_types: vec![JobType::FullTime],
        ..listed
    };
    assert_eq!(whole, expected);
    Ok(())
}

#[tokio::test]
async fn smartrecruiters_and_its_detail() -> Checked {
    let site = site(&[
        (
            "api.smartrecruiters.com/v1/companies/Freshworks/postings?limit=100&offset=0",
            fixture("smartrecruiters.json")?,
        ),
        (
            "api.smartrecruiters.com/v1/companies/Freshworks/postings/744000163333090",
            fixture("smartrecruiters-detail.json")?,
        ),
    ])
    .await?;
    let board = Board::find("https://careers.smartrecruiters.com/Freshworks")?;
    let listing = list(&board.url, &site.http).await??;
    assert!(listing.is_complete(), "{listing:?}");
    let listed = Posting {
        url: Some("https://jobs.smartrecruiters.com/Freshworks/744000163333090".to_string()),
        title: "GTM AI Engineer".to_string(),
        company: "Freshworks".to_string(),
        location_text: "San Mateo, CA, United States".to_string(),
        workplace: Workplace::Hybrid,
        posted_at: at("2026-11-23T22:01:11Z").map(|moment| moment + 63),
        posted_text: "2026-11-23T22:01:11.063Z".to_string(),
        job_types: vec![JobType::FullTime],
        source: "smartrecruiters",
        board_url: Some("https://jobs.smartrecruiters.com/Freshworks".to_string()),
        ..Posting::default()
    };
    assert_eq!(listing.postings[0], listed);
    assert_eq!(
        listing.postings[1].title,
        "Staff Backend AI Platform Engineer"
    );

    let whole = board.detail(listed.clone(), &site.http).await?;
    assert_reads(
        &whole.description,
        "Company Description\nSoftware should help a business move as one.",
        &[
            "\nJob Description\nWe are building the operating system",
            "\nQualifications\nWhat We're Looking For\n",
        ],
    );
    let expected = Posting {
        description: whole.description.clone(),
        salary_text: "202000 to 250000 USD YEARLY".to_string(),
        salary: pay(202_000, 250_000, "USD"),
        ..listed
    };
    assert_eq!(whole, expected);
    Ok(())
}

#[tokio::test]
async fn workable() -> Checked {
    let api = "apply.workable.com/api/v1/widget/accounts/huggingface?details=true";
    let jobs = whole_board(
        "https://apply.workable.com/huggingface/",
        api,
        "workable.json",
    )
    .await?;
    let titles: Vec<&str> = jobs
        .iter()
        .map(|(posting, _)| posting.title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "Open-Source Machine Learning Engineer - EMEA Remote",
            "Open-Source Machine Learning Engineer - US Remote",
            "Senior Open-Source Python Engineer, ML Developer Tools - EMEA Remote",
            "Senior Open-Source Python Engineer, ML Developer Tools - US Remote",
            "Wild Card",
        ]
    );
    let places: Vec<&str> = jobs
        .iter()
        .map(|(posting, _)| posting.location_text.as_str())
        .collect();
    assert_eq!(
        places,
        [
            "Paris, Île-de-France, France",
            "New York, New York, United States",
            "France",
            "United States",
            "United States",
        ]
    );
    assert_eq!(
        jobs[0].0,
        Posting {
            url: Some("https://apply.workable.com/j/81B46579FE".to_string()),
            title: titles[0].to_string(),
            company: "Hugging Face".to_string(),
            location_text: places[0].to_string(),
            workplace: Workplace::Remote,
            posted_at: at("2026-05-29T00:00:00Z"),
            posted_text: "2026-05-29".to_string(),
            job_types: vec![JobType::FullTime],
            source: "workable",
            board_url: Some("https://apply.workable.com/huggingface".to_string()),
            ..Posting::default()
        }
    );
    assert_reads(
        &jobs[0].1,
        "At Hugging Face, we're on a journey to democratize good AI.",
        &["\n- "],
    );
    Ok(())
}

#[tokio::test]
async fn bamboohr_and_its_detail() -> Checked {
    let site = site(&[
        (
            "thelabnyc.bamboohr.com/careers/list",
            fixture("bamboohr.json")?,
        ),
        (
            "thelabnyc.bamboohr.com/careers/256/detail",
            fixture("bamboohr-detail.json")?,
        ),
        (
            "budibase.bamboohr.com/careers/list",
            fixture("bamboohr-empty.json")?,
        ),
    ])
    .await?;
    let board = Board::find("https://thelabnyc.bamboohr.com/careers")?;
    let listing = list(&board.url, &site.http).await??;
    assert!(listing.is_complete(), "{listing:?}");
    assert_eq!(listing.postings.len(), 15);
    assert_eq!(
        (
            listing.postings[0].title.as_str(),
            listing.postings[0].workplace
        ),
        ("Freelance Designer", Workplace::Onsite)
    );
    let listed = Posting {
        url: Some("https://thelabnyc.bamboohr.com/careers/256".to_string()),
        title: "AI Developer".to_string(),
        company: "thelabnyc".to_string(),
        location_text: "New York, New York".to_string(),
        workplace: Workplace::Hybrid,
        job_types: vec![JobType::FullTime],
        source: "bamboohr",
        board_url: Some("https://thelabnyc.bamboohr.com".to_string()),
        ..Posting::default()
    };
    assert_eq!(listing.postings[2], listed);

    let whole = board.detail(listed.clone(), &site.http).await?;
    assert_reads(
        &whole.description,
        "Position Summary:\nAs an AI Developer, you will design, build, and optimize AI-powered tools",
        &["\n- Drive continuous innovation while maintaining security"],
    );
    let expected = Posting {
        description: whole.description.clone(),
        location_text: "New York, New York, United States".to_string(),
        posted_at: at("2026-08-04T00:00:00Z"),
        posted_text: "2026-08-04".to_string(),
        salary_text: "115,000".to_string(),
        salary: Some(Salary {
            min: Some(115_000),
            max: Some(115_000),
            currency: None,
        }),
        ..listed
    };
    assert_eq!(whole, expected);

    let empty = list("https://budibase.bamboohr.com/careers", &site.http).await??;
    assert_eq!((empty.postings.len(), empty.is_complete()), (0, true));
    Ok(())
}

#[tokio::test]
async fn breezy_and_its_detail() -> Checked {
    let page = "aimpoint-digital.breezy.hr/p/2ba45fb440c2-senior-ai-engineer-2027-us-col";
    let site = site(&[
        ("aimpoint-digital.breezy.hr/json", fixture("breezy.json")?),
        (page, fixture("breezy-detail.html")?),
    ])
    .await?;
    let board = Board::find("https://aimpoint-digital.breezy.hr/")?;
    let listing = list(&board.url, &site.http).await??;
    assert!(listing.is_complete(), "{listing:?}");
    let workplaces: Vec<Workplace> = listing
        .postings
        .iter()
        .map(|posting| posting.workplace)
        .collect();
    assert_eq!(
        workplaces,
        [vec![Workplace::Remote; 13], vec![Workplace::Hybrid]].concat()
    );
    let listed = Posting {
        url: Some(format!("https://{page}")),
        title: "Senior AI Engineer 2027 - US, COL".to_string(),
        company: "Aimpoint Digital".to_string(),
        location_text: "Atlanta, GA; Medellin, CO".to_string(),
        workplace: Workplace::Remote,
        posted_at: at("2026-12-18T18:38:05Z").map(|moment| moment + 159),
        posted_text: "2026-12-18T18:38:05.159Z".to_string(),
        job_types: vec![JobType::FullTime],
        source: "breezy",
        board_url: Some("https://aimpoint-digital.breezy.hr".to_string()),
        ..Posting::default()
    };
    assert_eq!(listing.postings[7], listed);

    let whole = board.detail(listed.clone(), &site.http).await?;
    assert_reads(
        &whole.description,
        "Aimpoint Digital is a market-leading data, AI, analytics",
        &["\n- "],
    );
    assert_eq!(
        whole,
        Posting {
            description: whole.description.clone(),
            ..listed
        }
    );
    Ok(())
}

#[tokio::test]
async fn personio() -> Checked {
    let jobs = whole_board(
        "https://ommax.jobs.personio.de/job/2550344?language=de",
        "ommax.jobs.personio.de/xml",
        "personio.xml",
    )
    .await?;
    let titles: Vec<&str> = jobs
        .iter()
        .map(|(posting, _)| posting.title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "(Senior) AI Engineer (m/w/d)",
            "Forward Deployed AI Engineer (m/w/d)"
        ]
    );
    assert_eq!(
        jobs[1].0,
        Posting {
            url: Some("https://ommax.jobs.personio.de/job/2550344".to_string()),
            title: titles[1].to_string(),
            company: "OMMAX".to_string(),
            location_text: "München; Berlin; London; Amsterdam; Mailand; Paris".to_string(),
            posted_at: at("2026-03-02T14:07:09Z"),
            posted_text: "2026-03-02T14:07:09+00:00".to_string(),
            job_types: vec![JobType::FullTime],
            source: "personio",
            board_url: Some("https://ommax.jobs.personio.de".to_string()),
            ..Posting::default()
        }
    );
    assert_reads(
        &jobs[0].1,
        "Wen wir suchen:\n- Du konzipierst, entwickelst und optimierst skalierbare AI-Plattformen",
        &["\nWas Du mitbringst:\n- Du verfügst über ein abgeschlossenes Studium"],
    );
    Ok(())
}

#[tokio::test]
async fn recruitee() -> Checked {
    let jobs = whole_board(
        "https://causalens.recruitee.com",
        "causalens.recruitee.com/api/offers/",
        "recruitee.json",
    )
    .await?;
    assert_eq!(jobs.len(), 1);
    assert_eq!(
        jobs[0].0,
        Posting {
            url: Some(
                "https://causalens.recruitee.com/o/lead-forward-deployed-ai-engineer".to_string()
            ),
            title: "Lead Forward-Deployed AI Engineer".to_string(),
            company: "causaLens".to_string(),
            location_text: "Anywhere in the US, District of Columbia, United States".to_string(),
            workplace: Workplace::Remote,
            posted_at: at("2026-11-03T15:04:47Z"),
            posted_text: "2026-11-03 15:04:47 UTC".to_string(),
            salary_text: "130000 to 200000 USD year".to_string(),
            salary: pay(130_000, 200_000, "USD"),
            job_types: vec![JobType::FullTime],
            source: "recruitee",
            board_url: Some("https://causalens.recruitee.com".to_string()),
            ..Posting::default()
        }
    );
    assert_reads(
        &jobs[0].1,
        "Why causaLens\n- The next Accenture will have no employees.",
        &["\nThe Role\n", "\n- "],
    );
    Ok(())
}

#[tokio::test]
async fn teamtailor() -> Checked {
    let jobs = whole_board(
        "https://graviteetopcoltd.teamtailor.com/jobs/8723711-forward-deployed-engineer-fde",
        "graviteetopcoltd.teamtailor.com/jobs.rss",
        "teamtailor.rss",
    )
    .await?;
    let job =
        |id: &str, title: &str, location: &str, workplace, date: &str, posted: &str| Posting {
            url: Some(format!("https://graviteetopcoltd.teamtailor.com/jobs/{id}")),
            title: title.to_string(),
            company: "Gravitee".to_string(),
            location_text: location.to_string(),
            workplace,
            posted_at: at(date),
            posted_text: posted.to_string(),
            source: "teamtailor",
            board_url: Some("https://graviteetopcoltd.teamtailor.com".to_string()),
            ..Posting::default()
        };
    let listed: Vec<Posting> = jobs.iter().map(|(posting, _)| posting.clone()).collect();
    assert_eq!(
        listed,
        [
            job(
                "8891420-forward-deployed-engineer-emesa",
                "Forward Deployed Engineer - EMESA",
                "London, United Kingdom",
                Workplace::Hybrid,
                "2026-12-15T19:25:45Z",
                "Tue, 15 Dec 2026 19:25:45 +0000",
            ),
            job(
                "8839593-communications-manager",
                "Communications Manager",
                "London, United Kingdom",
                Workplace::Unknown,
                "2026-12-03T19:25:49Z",
                "Thu, 03 Dec 2026 19:25:49 +0000",
            ),
            job(
                "8723711-forward-deployed-engineer-fde",
                "Forward Deployed Engineer (FDE)",
                "United States; Denver, United States",
                Workplace::Hybrid,
                "2026-11-12T18:39:38Z",
                "Thu, 12 Nov 2026 18:39:38 +0000",
            ),
        ]
    );
    for (_, description) in &jobs {
        assert_reads(description, "", &["\n- "]);
        assert!(description.len() > 200, "{description}");
    }
    Ok(())
}
