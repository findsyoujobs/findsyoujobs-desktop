use std::error::Error;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use findsyoujobs_sources::board::{Board, Listing, Rejected, SOURCES, Source};
use findsyoujobs_sources::http::{Http, Network, SourceError};
use findsyoujobs_sources::posting::{Posting, Workplace};
use serde_json::{Value, json};
use tokio::time::Instant;

use crate::Checked;
use crate::boards::{HOSTS, Read, Site, fixture, list, site};
use crate::server::{Answer, Request, Server, ok, redirect, reply};

struct Shape {
    source: &'static str,
    board: &'static str,
    api: &'static str,
    fixture: &'static str,
    jobs: &'static str,
    total: Option<&'static str>,
    title: &'static str,
    link: &'static str,
    place: &'static str,
    text: Option<&'static str>,
}

const SHAPES: &[Shape] = &[
    Shape {
        source: "greenhouse",
        board: "https://boards.greenhouse.io/anthropic",
        api: "boards-api.greenhouse.io/v1/boards/anthropic/jobs?content=true",
        fixture: "greenhouse.json",
        jobs: "/jobs",
        total: None,
        title: "title",
        link: "absolute_url",
        place: "location",
        text: Some("content"),
    },
    Shape {
        source: "lever",
        board: "https://jobs.lever.co/palantir",
        api: "api.lever.co/v0/postings/palantir?mode=json",
        fixture: "lever.json",
        jobs: "",
        total: None,
        title: "text",
        link: "hostedUrl",
        place: "categories",
        text: Some("description"),
    },
    Shape {
        source: "ashby",
        board: "https://jobs.ashbyhq.com/langchain",
        api: "api.ashbyhq.com/posting-api/job-board/langchain?includeCompensation=true",
        fixture: "ashby.json",
        jobs: "/jobs",
        total: None,
        title: "title",
        link: "jobUrl",
        place: "location",
        text: Some("descriptionHtml"),
    },
    Shape {
        source: "workday",
        board: "https://nvidia.wd5.myworkdayjobs.com/NVIDIAExternalCareerSite",
        api: "nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/NVIDIAExternalCareerSite/jobs",
        fixture: "workday.json",
        jobs: "/jobPostings",
        total: Some("total"),
        title: "title",
        link: "externalPath",
        place: "locationsText",
        text: None,
    },
    Shape {
        source: "smartrecruiters",
        board: "https://jobs.smartrecruiters.com/Freshworks",
        api: "api.smartrecruiters.com/v1/companies/Freshworks/postings?limit=100&offset=0",
        fixture: "smartrecruiters.json",
        jobs: "/content",
        total: Some("totalFound"),
        title: "name",
        link: "id",
        place: "location",
        text: None,
    },
    Shape {
        source: "workable",
        board: "https://apply.workable.com/huggingface",
        api: "apply.workable.com/api/v1/widget/accounts/huggingface?details=true",
        fixture: "workable.json",
        jobs: "/jobs",
        total: None,
        title: "title",
        link: "url",
        place: "locations",
        text: Some("description"),
    },
    Shape {
        source: "bamboohr",
        board: "https://thelabnyc.bamboohr.com",
        api: "thelabnyc.bamboohr.com/careers/list",
        fixture: "bamboohr.json",
        jobs: "/result",
        total: None,
        title: "jobOpeningName",
        link: "id",
        place: "location",
        text: None,
    },
    Shape {
        source: "breezy",
        board: "https://aimpoint-digital.breezy.hr",
        api: "aimpoint-digital.breezy.hr/json",
        fixture: "breezy.json",
        jobs: "",
        total: None,
        title: "name",
        link: "url",
        place: "locations",
        text: None,
    },
    Shape {
        source: "recruitee",
        board: "https://causalens.recruitee.com",
        api: "causalens.recruitee.com/api/offers/",
        fixture: "recruitee.json",
        jobs: "/offers",
        total: None,
        title: "title",
        link: "careers_url",
        place: "locations",
        text: Some("description"),
    },
    Shape {
        source: "remotive",
        board: "https://remotive.com",
        api: "remotive.com/api/remote-jobs",
        fixture: "remotive.json",
        jobs: "/jobs",
        total: None,
        title: "title",
        link: "url",
        place: "candidate_required_location",
        text: Some("description"),
    },
    Shape {
        source: "arbeitnow",
        board: "https://www.arbeitnow.com",
        api: "www.arbeitnow.com/api/job-board-api",
        fixture: "arbeitnow.json",
        jobs: "/data",
        total: None,
        title: "title",
        link: "url",
        place: "location",
        text: Some("description"),
    },
];

/// The sources with lists of another shape, which `open_boards.rs` and `feeds.rs` test.
const OTHERS: &[&str] = &["remoteok", "hackernews", "weworkremotely", "rss"];

const FEEDS: &[(&str, &str, &str, &str)] = &[
    (
        "personio",
        "https://ommax.jobs.personio.de",
        "ommax.jobs.personio.de/xml",
        "personio.xml",
    ),
    (
        "teamtailor",
        "https://graviteetopcoltd.teamtailor.com",
        "graviteetopcoltd.teamtailor.com/jobs.rss",
        "teamtailor.rss",
    ),
];

async fn read(board: &str, api: &str, body: &str) -> Result<Read, Box<dyn Error>> {
    let site = site(&[(api, body.to_string())]).await?;
    list(board, &site.http).await
}

impl Shape {
    async fn read_with(&self, change: impl FnOnce(&mut Value)) -> Result<Listing, Box<dyn Error>> {
        let mut body: Value = serde_json::from_str(&fixture(self.fixture)?)?;
        let jobs = body
            .pointer_mut(self.jobs)
            .and_then(Value::as_array_mut)
            .ok_or("no jobs in the fixture")?;
        jobs.truncate(2);
        change(jobs.first_mut().ok_or("no job in the fixture")?);
        let count = jobs.len();
        if let Some(total) = self.total {
            body[total] = json!(count);
        }
        Ok(read(self.board, self.api, &body.to_string()).await??)
    }

    async fn rejects(&self, what: &str, reason: &str, change: impl FnOnce(&mut Value)) -> Checked {
        let whole = self.read_with(|_| {}).await?;
        let listing = self.read_with(change).await?;
        let named = format!("{} with {what}", self.source);
        assert_eq!(
            listing.postings.len() + 1,
            whole.postings.len(),
            "{named}: {listing:?}"
        );
        let [Rejected { reason: said, .. }] = &listing.rejected[..] else {
            return Err(format!("{named}: {:?}", listing.rejected).into());
        };
        assert!(said.contains(reason), "{named}: {said}");
        let none_is_left = listing.postings.is_empty();
        assert_eq!(listing.is_complete(), !none_is_left, "{named}");
        assert_eq!(
            matches!(listing.stopped_by, Some(SourceError::NoneReadable { .. })),
            none_is_left,
            "{named}"
        );
        Ok(())
    }
}

fn remove(job: &mut Value, field: &str) {
    if let Some(job) = job.as_object_mut() {
        job.remove(field);
    }
}

#[test]
fn every_source_in_the_table_is_in_these_tests() {
    let tested: Vec<&str> = SHAPES
        .iter()
        .map(|shape| shape.source)
        .chain(FEEDS.iter().map(|(source, ..)| *source))
        .chain(OTHERS.iter().copied())
        .collect();
    let mut listed: Vec<&str> = SOURCES.iter().map(|source| source.name).collect();
    assert!(
        listed.iter().all(|name| tested.contains(name)),
        "{listed:?}"
    );
    listed.sort_unstable();
    listed.dedup();
    assert_eq!(listed.len(), tested.len(), "{listed:?}");
}

#[test]
fn the_ui_has_a_name_for_every_source() -> Checked {
    let words = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../ui/src/discover/words.ts"
    );
    let words = std::fs::read_to_string(words)?;
    for Source { name, .. } in SOURCES {
        assert!(words.contains(&format!("\n  {name}: \"")), "{name}");
    }
    Ok(())
}

#[tokio::test]
async fn an_empty_board_is_complete_and_has_no_job() -> Checked {
    for shape in SHAPES {
        let mut body: Value = serde_json::from_str(&fixture(shape.fixture)?)?;
        *body
            .pointer_mut(shape.jobs)
            .ok_or("no jobs in the fixture")? = json!([]);
        if let Some(total) = shape.total {
            body[total] = json!(0);
        }
        let own_page = shape.board.trim_start_matches("https://");
        let site = site(&[(shape.api, body.to_string()), (own_page, String::new())]).await?;
        let listing = list(shape.board, &site.http).await??;
        assert_eq!(
            (listing.postings.len(), listing.is_complete()),
            (0, true),
            "{}",
            shape.source
        );
    }
    for (source, board, api, name) in FEEDS {
        let body = fixture(name)?;
        let (item, end) = if *source == "personio" {
            ("<position>", "</position>")
        } else {
            ("<item>", "</item>")
        };
        let first = body.find(item).ok_or("no job in the feed")?;
        let last = body.rfind(end).ok_or("no job in the feed")? + end.len();
        let listing = read(board, api, &format!("{}{}", &body[..first], &body[last..])).await??;
        assert_eq!(
            (listing.postings.len(), listing.is_complete()),
            (0, true),
            "{source}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_company_smartrecruiters_does_not_know_is_not_an_empty_board() -> Checked {
    let server = Server::tls(HOSTS, |request| {
        match (request.host.as_str(), request.path.as_str()) {
            ("api.smartrecruiters.com", _) => ok(r#"{"totalFound": 0, "content": []}"#),
            ("jobs.smartrecruiters.com", "/") => ok("the home page"),
            _ => redirect("https://jobs.smartrecruiters.com/"),
        }
    })
    .await?;
    let unknown = "https://jobs.smartrecruiters.com/no-such-company";
    assert_eq!(
        list(unknown, &server.http()?).await?,
        Err(SourceError::BoardClosed {
            url: unknown.to_string()
        })
    );
    Ok(())
}

#[tokio::test]
async fn a_job_without_a_title_or_a_link_is_reported_and_the_rest_is_kept() -> Checked {
    for shape in SHAPES {
        let (title, link) = (shape.title, shape.link);
        let missing = |field: &str| format!("missing field `{field}`");
        shape
            .rejects("no title", &missing(title), |job| remove(job, title))
            .await?;
        shape
            .rejects("a renamed title", &missing(title), |job| {
                job["renamed"] = job[title].take();
                remove(job, title);
            })
            .await?;
        shape
            .rejects("a null title", "invalid type: null", |job| {
                job[title] = json!(null)
            })
            .await?;
        shape
            .rejects("a number as title", "invalid type: integer `7`", |job| {
                job[title] = json!(7)
            })
            .await?;
        shape
            .rejects("a blank title", "the title is empty", |job| {
                job[title] = json!(" <br> ")
            })
            .await?;
        shape
            .rejects("no link", &missing(link), |job| remove(job, link))
            .await?;
        shape
            .rejects("a list as link", "invalid type: sequence", |job| {
                job[link] = json!([])
            })
            .await?;
        shape
            .rejects("a number as place", "invalid type: integer `7`", |job| {
                job[shape.place] = json!(7)
            })
            .await?;
    }
    for shape in SHAPES
        .iter()
        .filter(|shape| shape.link.to_lowercase().contains("url"))
    {
        shape
            .rejects("a broken link", "is not a web address", |job| {
                job[shape.link] = json!("/jobs/1")
            })
            .await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_rejected_job_names_itself() -> Checked {
    let listing = SHAPES[0]
        .read_with(|job| job["location"] = json!("Paris"))
        .await?;
    assert_eq!(listing.rejected.len(), 1);
    assert_eq!(listing.rejected[0].job, "Forward Deployed Engineer");
    let nameless = SHAPES[0].read_with(|job| remove(job, "title")).await?;
    assert!(
        nameless.rejected[0].job.contains("5302966008"),
        "{:?}",
        nameless.rejected
    );
    Ok(())
}

#[tokio::test]
async fn a_workplace_greenhouse_leaves_out_comes_from_the_place_or_the_title() -> Checked {
    let on_site = json!([{"name": "Workplace Type", "value": "On-site"}]);
    for (stated, place, title, workplace) in [
        (json!(null), "Remote (US)", "Engineer", Workplace::Remote),
        (json!(null), "Hybrid, Pune", "Engineer", Workplace::Hybrid),
        (json!(null), "Pune", "Engineer (Remote)", Workplace::Remote),
        (json!(null), "Pune", "Engineer", Workplace::Unknown),
        (on_site, "Remote (US)", "Engineer", Workplace::Onsite),
    ] {
        let listing = SHAPES[0]
            .read_with(|job| {
                job["metadata"] = stated.clone();
                job["location"] = json!({"name": place});
                job["title"] = json!(title);
            })
            .await?;
        assert_eq!(
            listing.postings[0].workplace, workplace,
            "{stated} {place} {title}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_greenhouse_job_whose_location_names_no_place_is_in_its_offices() -> Checked {
    for (location, offices, place, workplace) in [
        (
            "Hybrid",
            json!([{"name": "Austin, TX"}, {"name": "London, United Kingdom"}]),
            "Hybrid (Austin, TX; London, United Kingdom; possibly more locations)",
            Workplace::Hybrid,
        ),
        (
            "In-Office",
            json!([{"name": "Remote India"}]),
            "In-Office (Remote India; possibly more locations)",
            Workplace::Onsite,
        ),
        (
            "Remote",
            json!([{"name": "US - Remote"}, {"name": "Remote"}, {"name": null}]),
            "Remote (US - Remote; possibly more locations)",
            Workplace::Remote,
        ),
        (
            "",
            json!([{"name": "Pune"}]),
            "Pune; possibly more locations",
            Workplace::Unknown,
        ),
        (
            "Remote",
            json!([{"name": "Remote"}]),
            "Remote",
            Workplace::Remote,
        ),
        ("Remote", json!(null), "Remote", Workplace::Remote),
        (
            "Pune",
            json!([{"name": "Austin, TX"}]),
            "Pune",
            Workplace::Unknown,
        ),
    ] {
        let listing = SHAPES[0]
            .read_with(|job| {
                job["metadata"] = json!(null);
                job["location"] = json!({"name": location});
                job["offices"] = offices.clone();
            })
            .await?;
        let read = &listing.postings[0];
        assert_eq!(
            (read.location_text.as_str(), read.workplace),
            (place, workplace),
            "{location} {offices}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_job_with_no_place_and_no_text_is_kept() -> Checked {
    for shape in SHAPES {
        for gone in [
            |job: &mut Value, field: &str| remove(job, field),
            |job: &mut Value, field: &str| {
                job[field] = json!(null);
            },
        ] {
            let whole = shape.read_with(|_| {}).await?;
            let listing = shape
                .read_with(|job| {
                    gone(job, shape.place);
                    for beside in ["offices", "country", "address"] {
                        gone(job, beside);
                    }
                    if let Some(text) = shape.text {
                        gone(job, text);
                    }
                })
                .await?;
            assert_eq!(
                (listing.postings.len(), listing.is_complete()),
                (whole.postings.len(), true),
                "{}",
                shape.source
            );
            let linked = match shape.source {
                "workday" => "Israel Tel Aviv; possibly more locations",
                _ => "",
            };
            assert_eq!(
                listing.postings[0].location_text, linked,
                "{}",
                shape.source
            );
            if !["lever", "recruitee"].contains(&shape.source) {
                assert_eq!(listing.postings[0].description, "", "{}", shape.source);
            }
        }
    }
    Ok(())
}

/// On 2026-12-26, 4 of the 842 jobs of `jobs.smartrecruiters.com/Intuitive` had an empty `typeOfEmployment`.
#[tokio::test]
async fn a_smartrecruiters_job_with_no_kind_of_employment_is_kept() -> Checked {
    let shape = SHAPES
        .iter()
        .find(|shape| shape.source == "smartrecruiters");
    let shape = shape.ok_or("no smartrecruiters")?;
    for kind in [json!({}), json!({ "label": null }), json!(null)] {
        let listing = shape
            .read_with(|job| job["typeOfEmployment"] = kind.clone())
            .await?;
        assert_eq!(listing.rejected, [], "{kind}");
        assert_eq!(listing.postings.len(), 2, "{kind}");
        assert_eq!(listing.postings[0].job_types, [], "{kind}");
    }
    Ok(())
}

#[tokio::test]
async fn a_long_text_and_html_in_a_title_are_read() -> Checked {
    let long = "x".repeat(100_000);
    for shape in SHAPES {
        let listing = shape
            .read_with(|job| {
                job[shape.title] = json!("<b>AI</b>  Engineer &amp; Lead");
                if let Some(text) = shape.text {
                    job[text] = json!(long);
                }
            })
            .await?;
        assert_eq!(
            listing.postings[0].title, "AI Engineer & Lead",
            "{}",
            shape.source
        );
        if shape.text.is_some() {
            assert!(
                listing.postings[0].description.contains(&long),
                "{}",
                shape.source
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_reply_that_is_not_the_boards_shape_is_an_error() -> Checked {
    for shape in SHAPES {
        let mut renamed: Value = serde_json::from_str(&fixture(shape.fixture)?)?;
        if let (Some(field), Some(board)) = (shape.jobs.strip_prefix('/'), renamed.as_object_mut())
        {
            let jobs = board.remove(field).ok_or("no jobs in the fixture")?;
            board.insert("renamed".to_string(), jobs);
        } else {
            renamed = json!({"jobs": renamed});
        }
        for body in [
            "",
            "null",
            "7",
            "<!DOCTYPE html><html><body>Sorry</body></html>",
            r#"{"error":"boom"}"#,
            &renamed.to_string(),
        ] {
            let result = read(shape.board, shape.api, body).await?;
            assert!(
                matches!(&result, Err(SourceError::BadReply { .. })),
                "{} read {body:.60}: {result:?}",
                shape.source
            );
        }
    }
    for (source, board, api, name) in FEEDS {
        let renamed = fixture(name)?
            .replace("position>", "opening>")
            .replace("channel>", "feed>");
        for body in ["", "{}", "<html><body>Sorry</body></html>", &renamed] {
            let result = read(board, api, body).await?;
            assert!(
                matches!(&result, Err(SourceError::BadReply { .. })),
                "{source} read {body:.60}: {result:?}"
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_feed_keeps_the_jobs_around_a_broken_one() -> Checked {
    let german = "<name>(Senior) AI Engineer (m/w/d)</name>";
    let english = "<title>Forward Deployed Engineer - EMESA</title>";
    let link = "<link>https://graviteetopcoltd.teamtailor.com/jobs/8891420-forward-deployed-engineer-emesa</link>";
    for (feed, from, to, reason) in [
        (0, german, "", "missing field `name`"),
        (0, german, "<name> </name>", "the title is empty"),
        (0, "<id>2579097</id>", "", "missing field `id`"),
        (1, english, "", "missing field `title`"),
        (1, english, "<title/>", "the title is empty"),
        (1, link, "<link>jobs/8891420</link>", "is not a web address"),
        (1, link, "", "missing field `link`"),
    ] {
        let (source, board, api, name) = FEEDS[feed];
        let body = fixture(name)?;
        let whole = read(board, api, &body).await??;
        assert!(body.contains(from), "{source} has no {from}");
        let listing = read(board, api, &body.replacen(from, to, 1)).await??;
        assert_eq!(listing.postings, whole.postings[1..], "{source} {from}");
        assert_eq!(listing.rejected.len(), 1, "{source} {from}");
        assert!(
            listing.rejected[0].reason.contains(reason),
            "{source}: {:?}",
            listing.rejected
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_feed_job_with_no_place_or_a_long_text_is_kept() -> Checked {
    let long = "y".repeat(100_000);
    let (_, board, api, name) = FEEDS[0];
    let body = fixture(name)?;
    let placeless = body
        .replace("<office>", "<floor>")
        .replace("</office>", "</floor>")
        .replacen("Du konzipierst", &format!("{long} Du konzipierst"), 1);
    let listing = read(board, api, &placeless).await??;
    assert_eq!((listing.postings.len(), listing.is_complete()), (2, true));
    assert_eq!(listing.postings[0].location_text, "");
    assert!(listing.postings[0].description.contains(&long));

    let (_, board, api, name) = FEEDS[1];
    let body = fixture(name)?;
    let placeless = body.replace("tt:location", "tt:floor").replacen(
        "<description>",
        &format!("<description>{long}"),
        2,
    );
    let listing = read(board, api, &placeless).await??;
    assert_eq!((listing.postings.len(), listing.is_complete()), (3, true));
    assert_eq!(listing.postings[0].location_text, "");
    assert!(listing.postings[0].description.contains(&long));
    Ok(())
}

#[tokio::test]
async fn a_board_that_is_gone_says_so_and_a_broken_one_keeps_its_status() -> Checked {
    let boards: Vec<&str> = SHAPES
        .iter()
        .map(|shape| shape.board)
        .chain(FEEDS.iter().map(|(_, board, ..)| *board))
        .collect();
    for status in [404, 410, 500] {
        let server = Server::tls(HOSTS, move |_| reply(status, &[], b"")).await?;
        let http = server.http()?;
        for board in &boards {
            let result = list(board, &http).await?;
            let closed = matches!(&result, Err(SourceError::BoardClosed { url }) if url == board);
            let broken = matches!(&result, Err(SourceError::Status { status: 500, .. }));
            assert_eq!(
                (closed, broken),
                (status != 500, status == 500),
                "{board} at {status}: {result:?}"
            );
        }
    }
    let bamboo = Server::tls(HOSTS, |request| match request.host.as_str() {
        "www.bamboohr.com" => ok("<html>BambooHR</html>"),
        _ => reply(302, &[("location", "https://www.bamboohr.com/")], b""),
    })
    .await?;
    let gone = list("https://thelabnyc.bamboohr.com", &bamboo.http()?).await?;
    let url = "https://thelabnyc.bamboohr.com".to_string();
    assert_eq!(gone.err(), Some(SourceError::BoardClosed { url }));
    Ok(())
}

#[tokio::test]
async fn a_workplace_the_source_leaves_out_comes_from_the_place_or_the_title() -> Checked {
    let ashby = SHAPES
        .iter()
        .find(|shape| shape.source == "ashby")
        .ok_or("no row for ashby")?;
    for (stated, place, title, workplace) in [
        (json!(null), "Remote (US)", "Engineer", Workplace::Remote),
        (json!(null), "Hybrid, Pune", "Engineer", Workplace::Hybrid),
        (json!(null), "Pune", "Engineer (Remote)", Workplace::Remote),
        (json!(null), "Pune", "Engineer", Workplace::Unknown),
        (
            json!("OnSite"),
            "Remote (US)",
            "Engineer",
            Workplace::Onsite,
        ),
    ] {
        let listing = ashby
            .read_with(|job| {
                job["workplaceType"] = stated.clone();
                job["location"] = json!(place);
                job["secondaryLocations"] = json!([]);
                job["title"] = json!(title);
            })
            .await?;
        assert_eq!(
            listing.postings[0].workplace, workplace,
            "{stated} {place} {title}"
        );
    }
    Ok(())
}

/// The words each source has for a workplace, from the recorded boards and from the 3 pages named here.
///
/// Lever: <https://github.com/lever/postings-api>. Teamtailor: <https://partner.teamtailor.com/job_boards>.
/// BambooHR: <https://www.bamboohr.com/product-updates/on-site-option-for-job-openings>.
#[tokio::test]
async fn a_sources_own_word_for_the_workplace_is_read() -> Checked {
    use Workplace::{Hybrid, Onsite, Remote, Unknown};
    for (source, changes, workplace) in [
        ("ashby", json!({"workplaceType": "Remote"}), Remote),
        ("ashby", json!({"workplaceType": "Hybrid"}), Hybrid),
        ("ashby", json!({"workplaceType": "OnSite"}), Onsite),
        ("lever", json!({"workplaceType": "remote"}), Remote),
        ("lever", json!({"workplaceType": "hybrid"}), Hybrid),
        ("lever", json!({"workplaceType": "onsite"}), Onsite),
        ("lever", json!({"workplaceType": "on-site"}), Onsite),
        ("lever", json!({"workplaceType": "unspecified"}), Unknown),
        (
            "smartrecruiters",
            json!({"location": {"remote": true}}),
            Remote,
        ),
        (
            "smartrecruiters",
            json!({"location": {"hybrid": true}}),
            Hybrid,
        ),
        ("smartrecruiters", json!({"location": {}}), Unknown),
        ("workable", json!({"telecommuting": true}), Remote),
        ("workable", json!({"telecommuting": false}), Unknown),
        ("bamboohr", json!({"locationType": "0"}), Onsite),
        ("bamboohr", json!({"locationType": "1"}), Remote),
        ("bamboohr", json!({"locationType": "2"}), Hybrid),
        ("bamboohr", json!({"locationType": "3"}), Unknown),
        (
            "breezy",
            json!({"location": {"remote_details": {"value": "remote"}}}),
            Remote,
        ),
        (
            "breezy",
            json!({"location": {"remote_details": {"value": "remote-location"}}}),
            Remote,
        ),
        (
            "breezy",
            json!({"location": {"remote_details": {"value": "hybrid"}}}),
            Hybrid,
        ),
        ("breezy", json!({"location": {}}), Unknown),
        (
            "recruitee",
            json!({"remote": true, "hybrid": false, "on_site": false}),
            Remote,
        ),
        (
            "recruitee",
            json!({"remote": false, "hybrid": true, "on_site": false}),
            Hybrid,
        ),
        (
            "recruitee",
            json!({"remote": false, "hybrid": false, "on_site": true}),
            Onsite,
        ),
        (
            "recruitee",
            json!({"remote": true, "hybrid": false, "on_site": true}),
            Unknown,
        ),
        (
            "recruitee",
            json!({"remote": false, "hybrid": false, "on_site": false}),
            Unknown,
        ),
    ] {
        let shape = SHAPES
            .iter()
            .find(|shape| shape.source == source)
            .ok_or("no row for the source")?;
        let listing = shape
            .read_with(|job| {
                job[shape.title] = json!("Engineer");
                remove(job, shape.place);
                for (field, value) in changes.as_object().into_iter().flatten() {
                    job[field] = value.clone();
                }
            })
            .await?;
        assert_eq!(
            listing.postings[0].workplace, workplace,
            "{source} {changes}"
        );
    }
    let (_, board, api, name) = FEEDS[1];
    let body = fixture(name)?;
    for (status, workplace) in [
        ("fully", Remote),
        ("hybrid", Hybrid),
        ("temporary", Unknown),
        ("none", Unknown),
    ] {
        let status = format!("<remoteStatus>{status}</remoteStatus>");
        let body = body.replacen("<remoteStatus>hybrid</remoteStatus>", &status, 1);
        let listing = read(board, api, &body).await??;
        assert_eq!(listing.postings[0].workplace, workplace, "{status}");
    }
    Ok(())
}

#[tokio::test]
async fn a_company_the_source_names_beats_the_name_in_the_link() -> Checked {
    let shape = SHAPES
        .iter()
        .find(|shape| shape.source == "smartrecruiters")
        .ok_or("no row for smartrecruiters")?;
    for (company, name) in [
        (json!({"name": "Freshworks Inc."}), "Freshworks Inc."),
        (json!({"name": " "}), "Freshworks"),
        (json!({}), "Freshworks"),
    ] {
        let listing = shape
            .read_with(|job| job["company"] = company.clone())
            .await?;
        assert_eq!(listing.postings[0].company, name, "{company}");
    }
    Ok(())
}

fn page(template: &Value, offset: usize, count: usize) -> String {
    let jobs: Vec<Value> = (offset..count.min(offset + 100))
        .map(|index| {
            let mut job = template["content"][0].clone();
            job["id"] = json!(format!("{}", 1_000 + index));
            job
        })
        .collect();
    json!({"offset": offset, "limit": 100, "totalFound": count, "content": jobs}).to_string()
}

fn offset(request: &Request) -> usize {
    request
        .path
        .rsplit("offset=")
        .next()
        .and_then(|text| text.parse().ok())
        .unwrap_or(usize::MAX)
}

async fn paged(
    respond: impl Fn(usize) -> Answer + Send + Sync + 'static,
) -> Result<(Server, Read), Box<dyn Error>> {
    let server = Server::tls(HOSTS, move |request| respond(offset(request))).await?;
    let board = "https://jobs.smartrecruiters.com/Freshworks";
    let listing = list(board, &server.http()?).await?;
    Ok((server, listing))
}

#[tokio::test]
async fn a_board_is_read_page_by_page_to_its_end() -> Checked {
    let template: Value = serde_json::from_str(&fixture("smartrecruiters.json")?)?;
    for (count, pages) in [(1, 1), (99, 1), (100, 1), (101, 2), (200, 2), (250, 3)] {
        let template = template.clone();
        let (server, listing) = paged(move |offset| ok(&page(&template, offset, count))).await?;
        let listing = listing?;
        assert_eq!(
            (listing.postings.len(), listing.is_complete()),
            (count, true),
            "{count}"
        );
        let asked: Vec<usize> = server.seen().iter().map(offset).collect();
        assert_eq!(
            asked,
            (0..pages).map(|page| page * 100).collect::<Vec<usize>>(),
            "{count}"
        );
        let last = listing
            .postings
            .last()
            .and_then(|posting| posting.url.clone());
        assert_eq!(
            last,
            Some(format!(
                "https://jobs.smartrecruiters.com/Freshworks/{}",
                999 + count
            ))
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_board_that_breaks_after_a_page_keeps_that_page_and_is_not_complete() -> Checked {
    let template: Value = serde_json::from_str(&fixture("smartrecruiters.json")?)?;
    let url = "https://jobs.smartrecruiters.com/Freshworks".to_string();
    let api =
        "https://api.smartrecruiters.com/v1/companies/Freshworks/postings?limit=100&offset=100"
            .to_string();
    let short = SourceError::Incomplete {
        url: url.clone(),
        listed: 100,
    };
    for (what, stopped_by) in [
        (
            "error",
            SourceError::Status {
                url: api,
                status: 500,
            },
        ),
        (
            "limit",
            SourceError::RateLimited {
                host: "api.smartrecruiters.com".to_string(),
                retry_after: Duration::from_secs(60),
            },
        ),
        ("empty", short.clone()),
        ("repeat", short),
    ] {
        let template = template.clone();
        let (server, listing) = paged(move |offset| match (offset, what) {
            (0, _) | (_, "repeat") => ok(&page(&template, 0, 250)),
            (_, "error") => reply(500, &[], b""),
            (_, "limit") => reply(429, &[], b""),
            _ => ok(&json!({"totalFound": 250, "content": []}).to_string()),
        })
        .await?;
        let listing = listing?;
        assert_eq!(listing.postings.len(), 100, "{what}");
        assert_eq!(listing.stopped_by, Some(stopped_by), "{what}");
        assert!(!listing.is_complete(), "{what}");
        assert_eq!(server.connections(), 2, "{what}");
    }
    Ok(())
}

/// The third read finds the last page, and asks for no page 2 times.
#[tokio::test]
async fn a_list_that_stopped_goes_on_from_the_page_it_did_not_get() -> Checked {
    let template: Value = serde_json::from_str(&fixture("smartrecruiters.json")?)?;
    let tries = AtomicUsize::new(0);
    let (server, listing) = paged(move |offset| {
        if offset == 100 && tries.fetch_add(1, Ordering::Relaxed) < 2 {
            return reply(500, &[], b"");
        }
        ok(&page(&template, offset, 250))
    })
    .await?;
    let mut listing = listing?;
    let board = Board::find("https://jobs.smartrecruiters.com/Freshworks")?;
    let http = server.http()?;
    board.go_on(&mut listing, &http).await;
    assert_eq!(
        (listing.postings.len(), listing.is_complete()),
        (100, false)
    );
    board.go_on(&mut listing, &http).await;
    assert_eq!((listing.postings.len(), listing.is_complete()), (250, true));
    board.go_on(&mut listing, &http).await;
    assert_eq!((listing.postings.len(), listing.is_complete()), (250, true));
    let asked: Vec<usize> = server.seen().iter().map(offset).collect();
    assert_eq!(asked, [0, 100, 100, 100, 200]);
    Ok(())
}

#[tokio::test]
async fn a_job_that_moves_to_the_next_page_during_the_read_is_listed_once() -> Checked {
    let template: Value = serde_json::from_str(&fixture("smartrecruiters.json")?)?;
    let (_, listing) = paged(move |offset| {
        let first = offset.saturating_sub(1);
        let mut body: Value =
            serde_json::from_str(&page(&template, first, 150)).unwrap_or_default();
        body["totalFound"] = json!(150);
        ok(&body.to_string())
    })
    .await?;
    let listing = listing?;
    let mut links: Vec<Option<String>> = listing
        .postings
        .iter()
        .map(|posting| posting.url.clone())
        .collect();
    links.dedup();
    assert_eq!(
        (links.len(), listing.postings.len(), listing.is_complete()),
        (150, 150, true)
    );
    Ok(())
}

#[tokio::test]
async fn a_board_that_lists_fewer_jobs_than_its_total_is_not_complete() -> Checked {
    let template: Value = serde_json::from_str(&fixture("smartrecruiters.json")?)?;
    for (what, listed, reads) in [("half a page repeats", 200, 3), ("nothing", 0, 1)] {
        let template = template.clone();
        let (server, listing) = paged(move |offset| {
            let mut body: Value =
                serde_json::from_str(&page(&template, offset / 2, 250)).unwrap_or_default();
            if what == "nothing" {
                body["content"] = json!([]);
            }
            ok(&body.to_string())
        })
        .await?;
        let listing = listing?;
        let url = "https://jobs.smartrecruiters.com/Freshworks".to_string();
        assert_eq!(listing.postings.len(), listed, "{what}");
        assert_eq!(
            listing.stopped_by,
            Some(SourceError::Incomplete { url, listed }),
            "{what}"
        );
        assert_eq!(server.connections(), reads, "{what}");
    }
    Ok(())
}

#[tokio::test]
async fn a_page_of_broken_jobs_does_not_end_the_read() -> Checked {
    let template: Value = serde_json::from_str(&fixture("smartrecruiters.json")?)?;
    let (_, listing) = paged(move |offset| {
        let mut template = template.clone();
        if offset == 100 {
            template["content"][0]["name"] = Value::Null;
        }
        ok(&page(&template, offset, 250))
    })
    .await?;
    let listing = listing?;
    assert_eq!((listing.postings.len(), listing.rejected.len()), (150, 100));
    assert_eq!(listing.stopped_by, None);
    assert!(listing.is_complete());
    Ok(())
}

async fn workday(count: usize) -> Result<(Server, Listing), Box<dyn Error>> {
    let template: Value = serde_json::from_str(&fixture("workday.json")?)?;
    let server = Server::tls(HOSTS, move |request| {
        let asked: Value = serde_json::from_str(&request.body).unwrap_or_default();
        let offset = asked["offset"].as_u64().unwrap_or_default() as usize;
        let jobs: Vec<Value> = (offset..count.min(offset + 20))
            .map(|index| {
                let mut job = template["jobPostings"][0].clone();
                job["externalPath"] = json!(format!("/job/Pune/Engineer_{index}"));
                job
            })
            .collect();
        let total = if offset == 0 { count } else { 0 };
        ok(&json!({"total": total, "jobPostings": jobs}).to_string())
    })
    .await?;
    let board = "https://nvidia.wd5.myworkdayjobs.com/NVIDIAExternalCareerSite";
    let listing = list(board, &server.http()?).await??;
    Ok((server, listing))
}

#[tokio::test]
async fn a_workday_board_is_read_past_the_page_that_states_no_total() -> Checked {
    let (server, listing) = workday(45).await?;
    assert_eq!(
        (
            listing.postings.len(),
            listing.is_complete(),
            server.connections()
        ),
        (45, true, 3)
    );
    Ok(())
}

#[tokio::test]
async fn a_workday_board_at_its_2000_job_limit_is_never_called_complete() -> Checked {
    let (server, listing) = workday(2000).await?;
    assert_eq!((listing.postings.len(), server.connections()), (2000, 100));
    let url = "https://nvidia.wd5.myworkdayjobs.com/NVIDIAExternalCareerSite".to_string();
    assert_eq!(
        listing.stopped_by,
        Some(SourceError::Incomplete { url, listed: 2000 })
    );
    let (_, listing) = workday(1980).await?;
    assert!(listing.is_complete());
    Ok(())
}

async fn timed(count: usize, pause_ms: RangeInclusive<u64>) -> Result<Duration, Box<dyn Error>> {
    let template: Value = serde_json::from_str(&fixture("smartrecruiters.json")?)?;
    let server = Server::tls(HOSTS, move |request| {
        ok(&page(&template, offset(request), count))
    })
    .await?;
    let http = Http::with(Network {
        pause_ms,
        ..server.network()
    })?;
    let started = Instant::now();
    let listing = list("https://jobs.smartrecruiters.com/Freshworks", &http).await??;
    assert_eq!(listing.postings.len(), count);
    Ok(started.elapsed())
}

#[tokio::test]
async fn the_read_pauses_between_pages_and_not_after_the_last() -> Checked {
    let hour = 3_600_000..=3_600_000;
    let one_page = timed(100, hour).await;
    assert!(one_page.is_ok(), "a board of 1 page waited");
    let three_pages = timed(250, 60..=60).await?;
    assert!(three_pages >= Duration::from_millis(120), "{three_pages:?}");
    Ok(())
}

struct Detail {
    board: &'static str,
    job: &'static str,
    api: &'static str,
    fixture: &'static str,
    text: &'static str,
}

const DETAILS: &[Detail] = &[
    Detail {
        board: "https://nvidia.wd5.myworkdayjobs.com/NVIDIAExternalCareerSite",
        job: "https://nvidia.wd5.myworkdayjobs.com/NVIDIAExternalCareerSite/job/Pune/Engineer_1",
        api: "nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/NVIDIAExternalCareerSite/job/Pune/Engineer_1",
        fixture: "workday-detail.json",
        text: "jobDescription",
    },
    Detail {
        board: "https://jobs.smartrecruiters.com/Freshworks",
        job: "https://jobs.smartrecruiters.com/Freshworks/7",
        api: "api.smartrecruiters.com/v1/companies/Freshworks/postings/7",
        fixture: "smartrecruiters-detail.json",
        text: "jobAd",
    },
    Detail {
        board: "https://thelabnyc.bamboohr.com",
        job: "https://thelabnyc.bamboohr.com/careers/7",
        api: "thelabnyc.bamboohr.com/careers/7/detail",
        fixture: "bamboohr-detail.json",
        text: "description",
    },
    Detail {
        board: "https://aimpoint-digital.breezy.hr",
        job: "https://aimpoint-digital.breezy.hr/p/7-engineer",
        api: "aimpoint-digital.breezy.hr/p/7-engineer",
        fixture: "breezy-detail.html",
        text: "description",
    },
];

fn listed(job: &str) -> Posting {
    Posting {
        url: Some(job.to_string()),
        title: "Engineer".to_string(),
        location_text: "Pune".to_string(),
        ..Posting::default()
    }
}

#[tokio::test]
async fn a_detail_without_its_text_is_an_error() -> Checked {
    for detail in DETAILS {
        let body = fixture(detail.fixture)?;
        let field = format!("\"{}\"", detail.text);
        assert!(body.contains(&field), "{} has no {field}", detail.fixture);
        let renamed = body.replace(&field, "\"renamed\"");
        for page in ["", "{}", "<html>Sorry</html>", &renamed] {
            let site = site(&[(detail.api, page.to_string())]).await?;
            let result = Board::find(detail.board)?
                .detail(listed(detail.job), &site.http)
                .await;
            assert!(
                matches!(&result, Err(SourceError::BadReply { .. })),
                "{} read {page:.60}: {result:?}",
                detail.job
            );
        }
        let gone = site(&[]).await?;
        let result = Board::find(detail.board)?
            .detail(listed(detail.job), &gone.http)
            .await;
        assert!(
            matches!(&result, Err(SourceError::PostingGone { url }) if url == detail.job),
            "{result:?}"
        );
        assert_eq!(gone.server.connections(), 1);
    }
    Ok(())
}

#[tokio::test]
async fn a_detail_that_names_no_place_keeps_the_listed_one() -> Checked {
    for detail in &DETAILS[..3] {
        let body = fixture(detail.fixture)?
            .replace("\"location\"", "\"renamed\"")
            .replace("\"additionalLocations\"", "\"more\"")
            .replace("\"country\"", "\"nation\"");
        let site = site(&[(detail.api, body)]).await?;
        let whole = Board::find(detail.board)?
            .detail(listed(detail.job), &site.http)
            .await?;
        assert_eq!(whole.location_text, "Pune", "{}", detail.job);
        assert!(whole.description.len() > 200, "{}", detail.job);
    }
    Ok(())
}

#[tokio::test]
async fn a_source_with_whole_listings_makes_no_detail_request() -> Checked {
    let Site { server, http } = site(&[]).await?;
    let posting = listed("https://jobs.lever.co/palantir/1");
    let board = Board::find("https://jobs.lever.co/palantir")?;
    assert_eq!(board.detail(posting.clone(), &http).await?, posting);
    assert_eq!(server.connections(), 0);
    Ok(())
}

#[tokio::test]
async fn a_detail_needs_a_link_from_its_own_board() -> Checked {
    let Site { server, http } = site(&[]).await?;
    for detail in DETAILS {
        let board = Board::find(detail.board)?;
        for posting in [
            listed("https://elsewhere.example/job/1"),
            Posting {
                url: None,
                ..listed("")
            },
        ] {
            let refused = board.detail(posting, &http).await;
            assert!(
                matches!(&refused, Err(SourceError::BadUrl { .. })),
                "{}: {refused:?}",
                detail.board
            );
        }
    }
    assert_eq!(server.connections(), 0);
    Ok(())
}

#[test]
fn any_link_into_a_board_finds_it() -> Checked {
    for (url, source, board) in [
        (
            "https://boards.greenhouse.io/gleanwork/jobs/4006734005",
            "greenhouse",
            "https://boards.greenhouse.io/gleanwork",
        ),
        (
            "https://job-boards.greenhouse.io/gleanwork?gh_src=x",
            "greenhouse",
            "https://boards.greenhouse.io/gleanwork",
        ),
        (
            "https://job-boards.eu.greenhouse.io/acme",
            "greenhouse",
            "https://boards.eu.greenhouse.io/acme",
        ),
        (
            "https://boards.greenhouse.io/embed/job_board?for=acme",
            "greenhouse",
            "https://boards.greenhouse.io/acme",
        ),
        (
            "https://jobs.eu.lever.co/acme/1/apply",
            "lever",
            "https://jobs.eu.lever.co/acme",
        ),
        (
            "HTTPS://Jobs.AshbyHQ.com/Acme%20Labs/1",
            "ashby",
            "https://jobs.ashbyhq.com/Acme%20Labs",
        ),
        (
            "https://acme.wd1.myworkdayjobs.com/Sites/job/Pune/X_1",
            "workday",
            "https://acme.wd1.myworkdayjobs.com/Sites",
        ),
        (
            "https://acme.wd1.myworkdayjobs.com/en-careers/job/Pune/X_1",
            "workday",
            "https://acme.wd1.myworkdayjobs.com/en-careers",
        ),
        (
            "https://acme.wd1.myworkdayjobs.com/en-US/Careers/job/Pune/X_1",
            "workday",
            "https://acme.wd1.myworkdayjobs.com/Careers",
        ),
        (
            "https://acme.wd103.myworkdayjobs.com/Careers",
            "workday",
            "https://acme.wd103.myworkdayjobs.com/Careers",
        ),
        (
            "https://acme.wd1.myworkdayjobs.com/fr-CA/Careers/",
            "workday",
            "https://acme.wd1.myworkdayjobs.com/Careers",
        ),
        (
            "https://careers.smartrecruiters.com/Acme/7-engineer",
            "smartrecruiters",
            "https://jobs.smartrecruiters.com/Acme",
        ),
        (
            "https://apply.workable.com/acme/j/81B46579FE/",
            "workable",
            "https://apply.workable.com/acme",
        ),
        (
            "https://acme.bamboohr.com/careers/7",
            "bamboohr",
            "https://acme.bamboohr.com",
        ),
        (
            "https://acme.breezy.hr/p/7-engineer",
            "breezy",
            "https://acme.breezy.hr",
        ),
        (
            "https://acme.jobs.personio.com/job/7?display=en",
            "personio",
            "https://acme.jobs.personio.com",
        ),
        (
            "https://acme.recruitee.com/o/engineer",
            "recruitee",
            "https://acme.recruitee.com",
        ),
        (
            "https://acme.teamtailor.com/jobs/7-engineer",
            "teamtailor",
            "https://acme.teamtailor.com",
        ),
        (
            "https://acme.na.teamtailor.com/jobs",
            "teamtailor",
            "https://acme.na.teamtailor.com",
        ),
    ] {
        let found = Board::find(url)?;
        assert_eq!(
            (found.source.name, found.url.as_str()),
            (source, board),
            "{url}"
        );
        let again = Board::find(board)?;
        assert_eq!(
            (again.source.name, again.url.as_str()),
            (source, board),
            "{board} again"
        );
    }
    Ok(())
}

#[test]
fn a_link_that_is_no_board_is_refused() {
    for url in [
        "https://careers.example/jobs",
        "https://boards.greenhouse.io/",
        "https://boards.greenhouse.io/embed/job_board",
        "https://boards.greenhouse.io/embed/job_board?for=",
        "https://boards.greenhouse.io/embed/job_board?for=acme/../other",
        "https://jobs.lever.co",
        "https://jobs.ashbyhq.com/",
        "https://acme.wd1.myworkdayjobs.com/",
        "https://acme.wd1.myworkdayjobs.com/en-US",
        "https://acme.wd1.myworkdayjobs.com/wday/cxs/acme/Careers/jobs",
        "https://acme.myworkdayjobs.com/Careers",
        "https://www.smartrecruiters.com/Acme",
        "https://apply.workable.com/j/81B46579FE",
        "https://www.bamboohr.com/careers",
        "https://bamboohr.com/careers",
        "https://app.breezy.hr/signin",
        "https://api.recruitee.com/c/1",
        "https://www.teamtailor.com/en",
        "https://personio.de",
        "https://jobs.lever.co.evil.example/acme",
        "https://evilbamboohr.com/careers",
    ] {
        let refused = Board::find(url);
        assert!(
            matches!(&refused, Err(SourceError::UnknownBoard { url: named }) if named == url),
            "{url}: {refused:?}"
        );
    }
    assert!(matches!(
        Board::find("jobs.lever.co/acme"),
        Err(SourceError::BadUrl { .. })
    ));
}

#[tokio::test]
async fn a_european_board_is_read_from_the_1_greenhouse_server_and_from_levers_european_one()
-> Checked {
    let greenhouse = "boards-api.greenhouse.io/v1/boards/acme/jobs?content=true";
    let lever = "api.eu.lever.co/v0/postings/acme?mode=json";
    let Site { http, .. } = site(&[
        (greenhouse, fixture("greenhouse.json")?),
        (lever, fixture("lever.json")?),
    ])
    .await?;
    for board in [
        "https://boards.eu.greenhouse.io/acme",
        "https://jobs.eu.lever.co/acme",
    ] {
        assert_eq!(list(board, &http).await??.postings.len(), 3, "{board}");
    }
    Ok(())
}

#[test]
fn a_board_failure_reads_as_a_sentence() {
    let url = "https://jobs.lever.co/acme".to_string();
    for (error, says) in [
        (
            SourceError::UnknownBoard { url: url.clone() },
            "https://jobs.lever.co/acme is not a job board the app can read",
        ),
        (
            SourceError::BoardClosed { url: url.clone() },
            "https://jobs.lever.co/acme is closed or does not exist",
        ),
        (
            SourceError::BadReply {
                url: url.clone(),
                reason: "missing field `jobs`".to_string(),
            },
            "https://jobs.lever.co/acme sent a reply the app can't read: missing field `jobs`",
        ),
        (
            SourceError::Incomplete { url, listed: 2000 },
            "https://jobs.lever.co/acme listed 2000 jobs and has more",
        ),
    ] {
        assert_eq!(error.to_string(), says);
    }
}
