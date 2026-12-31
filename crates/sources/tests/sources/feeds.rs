//! RSS and Atom feeds of jobs, read from recorded answers.

use std::error::Error;

use findsyoujobs_sources::board::{Board, Listing};
use findsyoujobs_sources::http::SourceError;
use findsyoujobs_sources::posting::{JobType, Posting, Workplace};

use crate::Checked;
use crate::boards::{assert_reads, at, fixture, list, pay, site};

const JOBICY: &str = "https://jobicy.com/?feed=job_feed";
const LANDING: &str = "https://landing.jobs/feed";

async fn read(feed: &str, body: &str) -> Result<Result<Listing, SourceError>, Box<dyn Error>> {
    let address = feed.trim_start_matches("https://");
    let site = site(&[(address, body.to_string())]).await?;
    list(feed, &site.http).await
}

/// The jobs of a feed without their texts, and the text of the first one.
async fn jobs(feed: &str, body: &str) -> Result<(Vec<Posting>, String), Box<dyn Error>> {
    let listing = read(feed, body).await??;
    assert_eq!(listing.rejected, []);
    assert!(listing.is_complete(), "{:?}", listing.stopped_by);
    let first = listing
        .postings
        .first()
        .ok_or("no job")?
        .description
        .clone();
    let without_text = |job: Posting| Posting {
        description: String::new(),
        ..job
    };
    Ok((
        listing.postings.into_iter().map(without_text).collect(),
        first,
    ))
}

#[tokio::test]
async fn we_work_remotely_names_the_company_in_the_title() -> Checked {
    let api = "weworkremotely.com/remote-jobs.rss";
    let site = site(&[(api, fixture("weworkremotely.xml")?)]).await?;
    let listing = list(
        "https://weworkremotely.com/remote-jobs/search?term=rust",
        &site.http,
    )
    .await??;
    assert_eq!((listing.rejected.len(), listing.is_complete()), (0, true));
    let job = Posting {
        description: String::new(),
        ..listing.postings[0].clone()
    };
    let link = "https://weworkremotely.com/remote-jobs/proxify-ab-senior-cybersecurity-engineer";
    assert_eq!(
        job,
        Posting {
            url: Some(link.to_string()),
            title: "Senior Cybersecurity Engineer".to_string(),
            company: "Proxify AB".to_string(),
            location_text: "Anywhere".to_string(),
            workplace: Workplace::Remote,
            job_types: vec![JobType::FullTime],
            posted_at: at("2026-12-30T12:05:00Z"),
            posted_text: "Wed, 30 Dec 2026 12:05:00 +0000".to_string(),
            source: "weworkremotely",
            board_url: Some("https://weworkremotely.com".to_string()),
            ..Posting::default()
        }
    );
    assert_reads(
        &listing.postings[0].description,
        "Headquarters: Sweden",
        &["\n- "],
    );
    let others = listing.postings[1..].iter();
    let others: Vec<_> = others
        .map(|job| {
            (
                job.company.as_str(),
                job.title.as_str(),
                job.location_text.as_str(),
                job.workplace,
            )
        })
        .collect();
    assert_eq!(
        others,
        [
            (
                "Expensify",
                "Customer Success Manager",
                "\u{1f1fa}\u{1f1f8} United States of America",
                Workplace::Remote
            ),
            (
                "System One",
                "Software QA / Test Automation Engineer - 2 positions - 100% remote",
                "USA Only",
                Workplace::Remote
            ),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_feed_with_an_element_for_each_fact_is_read_by_their_names() -> Checked {
    let (jobs, text) = jobs(JOBICY, &fixture("jobicy.xml")?).await?;
    let link =
        "https://jobicy.com/jobs/173529-sterrennacht-catalan-audio-transcription-adjudicator-2";
    assert_eq!(
        jobs[0],
        Posting {
            url: Some(link.to_string()),
            title: "Sterrennacht Catalan \u{2013} Audio Transcription Adjudicator".to_string(),
            company: "Welo Global".to_string(),
            location_text: "Spain".to_string(),
            job_types: vec![JobType::Contract],
            posted_at: at("2026-12-30T17:12:23Z"),
            posted_text: "Wed, 30 Dec 2026 17:12:23 +0000".to_string(),
            salary_text: "19.9 to 19.9 USD hourly".to_string(),
            salary: pay(41_392, 41_392, "USD"),
            source: "rss",
            board_url: Some(JOBICY.to_string()),
            ..Posting::default()
        }
    );
    assert_reads(
        &text,
        "Role summary\nProduce accurate, human-generated",
        &["Project"],
    );
    let other = &jobs[1];
    assert_eq!(
        (other.title.as_str(), other.company.as_str(), &other.salary),
        (
            "Premier Corporate Travel Consultant, Fashion & Executive Travel",
            "TripActions",
            &None
        )
    );
    Ok(())
}

#[tokio::test]
async fn a_fact_is_read_under_each_name_that_a_feed_gives_it() -> Checked {
    let whole = fixture("jobicy.xml")?.replace("<description>", "<teaser>");
    let whole = whole.replace("</description>", "</teaser>");
    let read = jobs(JOBICY, &whole).await?;
    for (name, others) in [
        (
            "job_listing:company",
            vec!["himalayasJobs:companyName", "author"],
        ),
        ("pubDate", vec!["published", "dc:date", "updated"]),
        (
            "job_listing:location",
            vec!["region", "himalayasJobs:locationRestriction"],
        ),
        ("content:encoded", vec!["content", "description", "summary"]),
    ] {
        for other in others {
            assert!(whole.contains(&format!("<{name}>")), "{name}");
            let body = whole.replace(&format!("<{name}>"), &format!("<{other}>"));
            let body = body.replace(&format!("</{name}>"), &format!("</{other}>"));
            assert_eq!(jobs(JOBICY, &body).await?, read, "{other}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn an_atom_feed_is_read_by_the_links_and_the_author_of_its_entries() -> Checked {
    let (jobs, text) = jobs(LANDING, &fixture("landing-jobs.xml")?).await?;
    assert_eq!(
        jobs[0],
        Posting {
            url: Some(
                "https://landing.jobs/at/we-are-meta/incident-response-analyst-in-lisbon"
                    .to_string()
            ),
            title: "Incident Response Analyst".to_string(),
            company: "We are META".to_string(),
            location_text: "Lisbon, Portugal".to_string(),
            job_types: vec![JobType::Contract],
            posted_at: at("2026-12-21T17:28:15Z"),
            posted_text: "2026-12-21T17:28:15Z".to_string(),
            source: "rss",
            board_url: Some(LANDING.to_string()),
            ..Posting::default()
        }
    );
    assert_reads(
        &text,
        "At We are META (Permanent / Contractor), in Lisbon",
        &[],
    );
    assert_eq!(
        (jobs[1].title.as_str(), jobs[1].location_text.as_str()),
        ("Staff Fullstack Developer (Java & React.js)", "")
    );
    Ok(())
}

#[tokio::test]
async fn the_titles_of_a_feed_all_name_the_company_in_the_same_way() -> Checked {
    let feed = "https://landing.jobs/remote-jobs/index.xml";
    let item = |title: &str, more: &str| {
        let link = format!("https://landing.jobs/{}", title.len());
        format!("<item><title>{title}</title><link>{link}</link>{more}</item>")
    };
    let none = "";
    let own = "<job:company>Acme</job:company>";
    for (titles, reads) in [
        (
            vec![
                ("Analyst: Growth at CDW", none),
                ("Nurse at night at Mercy", none),
            ],
            vec![("Analyst: Growth", "CDW"), ("Nurse at night", "Mercy")],
        ),
        (
            vec![
                ("Acme: Lead: Growth at scale", none),
                ("Initech: Pilot at sea", none),
            ],
            vec![
                ("Lead: Growth at scale", "Acme"),
                ("Pilot at sea", "Initech"),
            ],
        ),
        (
            vec![
                ("Product Manager // hypd.ai", none),
                ("Pilot // Podiom", none),
            ],
            vec![("Product Manager", "hypd.ai"), ("Pilot", "Podiom")],
        ),
        (
            vec![("Pilot at Acme", own), ("Pilot at night at Acme", own)],
            vec![("Pilot", "Acme"), ("Pilot at night", "Acme")],
        ),
        (
            vec![("Pilot at night", own), ("Looking at stars", own)],
            vec![("Pilot at night", "Acme"), ("Looking at stars", "Acme")],
        ),
    ] {
        let items = titles.iter().map(|(title, more)| item(title, more));
        let body = format!(
            "<rss><channel>{}</channel></rss>",
            items.collect::<String>()
        );
        let (jobs, _) = jobs(feed, &body).await?;
        let read = jobs
            .iter()
            .map(|job| (job.title.as_str(), job.company.as_str()));
        assert_eq!(read.collect::<Vec<_>>(), reads, "{titles:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_feed_names_each_job_it_can_not_read() -> Checked {
    let whole = fixture("landing-jobs.xml")?;
    let author = "<name>We are META</name>";
    let title = "<title>Incident Response Analyst</title>";
    let link = "<link rel=\"alternate\" type=\"text/html\" href=\"https://landing.jobs/at";
    for (from, to, reason) in [
        (author, "", "the company is empty"),
        (title, "", "the title is empty"),
        (
            link,
            "<link rel=\"self\" href=\"https://landing.jobs/at",
            "missing field `link`",
        ),
        (link, "<link href=\"/at", "is not a web address"),
    ] {
        assert!(whole.contains(from), "{from}");
        let listing = read(LANDING, &whole.replacen(from, to, 1)).await??;
        assert_eq!(listing.postings.len(), 1, "{from}");
        let said = &listing.rejected[0].reason;
        assert!(said.contains(reason), "{from}: {said}");
    }
    Ok(())
}

#[tokio::test]
async fn an_empty_feed_is_no_error_and_a_page_that_is_no_feed_is_1() -> Checked {
    for empty in [
        "<rss version=\"2.0\"><channel><title>Jobs</title></channel></rss>",
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"/>",
        "<rdf:RDF><channel><title>jobs.perl.org</title></channel></rdf:RDF>",
    ] {
        let listing = read(LANDING, empty).await??;
        assert_eq!(
            (listing.postings.len(), listing.is_complete()),
            (0, true),
            "{empty}"
        );
    }
    for broken in [
        "",
        "{}",
        "<!DOCTYPE html><html><body>Sorry</body></html>",
        "<rss><channel><item><title>Pilot</titel></item></channel></rss>",
    ] {
        let result = read(LANDING, broken).await?;
        assert!(
            matches!(result, Err(SourceError::BadReply { .. })),
            "{broken}: {result:?}"
        );
    }
    Ok(())
}

#[test]
fn a_feed_is_known_by_its_address() -> Checked {
    for (link, url) in [
        ("https://nodesk.co/remote-jobs/index.xml", None),
        (
            "https://Example.com/Jobs.RSS#top",
            Some("https://example.com/Jobs.RSS"),
        ),
        ("https://himalayas.app/jobs/rss", None),
        ("https://www.python.org/jobs/feed/rss/", None),
        ("https://example.com/careers.atom", None),
        (JOBICY, None),
    ] {
        let board = Board::find(link)?;
        assert_eq!(
            (board.source.name, board.url.as_str()),
            ("rss", url.unwrap_or(link))
        );
    }
    for link in [
        "https://example.com/feedback",
        "https://example.com/jobs",
        "https://example.com/?q=feed",
    ] {
        let found = Board::find(link).map(|board| board.url);
        assert!(
            matches!(found, Err(SourceError::UnknownBoard { .. })),
            "{link}"
        );
    }
    assert_eq!(
        Board::find("https://remotive.com/remote-jobs/feed")?
            .source
            .name,
        "remotive"
    );
    Ok(())
}
