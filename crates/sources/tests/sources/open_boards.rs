//! The boards that list the newest jobs of many companies, read from recorded answers.

use std::error::Error;

use findsyoujobs_sources::board::{Board, Listing, Rejected, lists_newest};
use findsyoujobs_sources::http::SourceError;
use findsyoujobs_sources::posting::{JobType, Posting, Workplace};
use serde_json::{Value, json};

use crate::Checked;
use crate::boards::{HOSTS, assert_reads, at, fixture, list, pay, site};
use crate::server::{Server, ok, reply};

const REMOTEOK: (&str, &str) = ("https://remoteok.com", "remoteok.com/api");
const REMOTIVE: (&str, &str) = ("https://remotive.com", "remotive.com/api/remote-jobs");
const ARBEITNOW: (&str, &str) = (
    "https://www.arbeitnow.com",
    "www.arbeitnow.com/api/job-board-api",
);
const HACKERNEWS: &str = "https://news.ycombinator.com";
const THREADS: &str =
    "hn.algolia.com/api/v1/search_by_date?tags=story,author_whoishiring&hitsPerPage=20";
const COMMENTS: &str =
    "hn.algolia.com/api/v1/search_by_date?tags=comment,story_50716606&hitsPerPage=1000";

/// The first job that a board lists, without its text, and that text.
fn first(listing: &Listing) -> Result<(Posting, String), Box<dyn Error>> {
    let first = listing.postings.first().ok_or("no job")?.clone();
    let text = first.description.clone();
    let description = String::new();
    Ok((
        Posting {
            description,
            ..first
        },
        text,
    ))
}

fn places(listing: &Listing) -> Vec<(&str, Workplace)> {
    let place = |job: &'_ Posting| job.workplace;
    let jobs = listing.postings.iter();
    jobs.map(|job| (job.location_text.as_str(), place(job)))
        .collect()
}

#[tokio::test]
async fn remoteok() -> Checked {
    let (board, api) = REMOTEOK;
    let site = site(&[(api, fixture("remoteok.json")?)]).await?;
    let listing = list("https://remoteok.com/remote-dev-jobs", &site.http).await??;
    assert_eq!((listing.rejected.len(), listing.is_complete()), (0, true));
    let (job, text) = first(&listing)?;
    let link = "https://remoteok.com/remote-jobs/remote-customer-experience-manager-protective-life-1139547";
    assert_eq!(
        job,
        Posting {
            url: Some(link.to_string()),
            title: "Customer Experience Manager".to_string(),
            company: "Protective Life".to_string(),
            location_text: "US Only".to_string(),
            workplace: Workplace::Remote,
            posted_at: at("2026-12-28T15:20:15Z"),
            posted_text: "2026-12-28T15:20:15+00:00".to_string(),
            salary_text: "61000 to 80000 USD year".to_string(),
            salary: pay(61_000, 80_000, "USD"),
            source: "remoteok",
            board_url: Some(board.to_string()),
            ..Posting::default()
        }
    );
    assert_reads(
        &text,
        "The work we do has an impact on millions of lives",
        &["We help protect our customers against life\u{2019}s uncertainties."],
    );
    assert!(!text.contains('\u{c2}'), "{text}");
    assert_eq!(
        places(&listing),
        [
            ("US Only", Workplace::Remote),
            ("Anywhere", Workplace::Remote),
            ("", Workplace::Remote),
        ]
    );
    assert_eq!(listing.postings[1].salary, None);
    assert_eq!(listing.postings[1].salary_text, "");
    Ok(())
}

#[tokio::test]
async fn remoteok_letters_that_were_never_broken_stay() -> Checked {
    let mut body: Value = serde_json::from_str(&fixture("remoteok.json")?)?;
    body[1]["position"] = json!("Développeur · Zürich â\u{80}\u{93} 日本");
    let site = site(&[(REMOTEOK.1, body.to_string())]).await?;
    let listing = list(REMOTEOK.0, &site.http).await??;
    assert_eq!(
        listing.postings[0].title,
        "Développeur · Zürich \u{2013} 日本"
    );
    Ok(())
}

#[tokio::test]
async fn remotive() -> Checked {
    let (board, api) = REMOTIVE;
    let site = site(&[(api, fixture("remotive.json")?)]).await?;
    let listing = list(
        "https://remotive.com/remote-jobs/software-development",
        &site.http,
    )
    .await??;
    assert_eq!((listing.rejected.len(), listing.is_complete()), (0, true));
    let (job, text) = first(&listing)?;
    let link = "https://remotive.com/remote-jobs/software-development/tech-lead-full-stack-rails-engineer-2069746";
    assert_eq!(
        job,
        Posting {
            url: Some(link.to_string()),
            title: "Tech Lead Full-Stack Rails Engineer".to_string(),
            company: "Mitre Media".to_string(),
            location_text: "USA, Canada, USA timezones".to_string(),
            workplace: Workplace::Remote,
            job_types: vec![JobType::FullTime],
            posted_at: at("2026-12-14T20:34:41Z"),
            posted_text: "2026-12-14T20:34:41".to_string(),
            salary_text: "$170k - $200k".to_string(),
            salary: pay(170_000, 200_000, "USD"),
            source: "remotive",
            board_url: Some(board.to_string()),
            ..Posting::default()
        }
    );
    assert_reads(&text, "About Mitre Media", &[]);
    let jobs = listing.postings.iter();
    let jobs: Vec<_> = jobs
        .map(|job| {
            (
                job.location_text.as_str(),
                &job.job_types[..],
                job.salary.clone(),
            )
        })
        .collect();
    let contract = &[JobType::Contract][..];
    assert_eq!(
        jobs[1..],
        [
            ("Anywhere", contract, pay(42_000, 60_000, "USD")),
            ("USA", contract, pay(29_120, 41_600, "USD")),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn arbeitnow() -> Checked {
    let (board, api) = ARBEITNOW;
    let site = site(&[(api, fixture("arbeitnow.json")?)]).await?;
    let listing = list("https://www.arbeitnow.com/jobs/berlin", &site.http).await??;
    assert_eq!((listing.rejected.len(), listing.is_complete()), (0, true));
    let (job, text) = first(&listing)?;
    let link = "https://www.arbeitnow.com/jobs/companies/staffbase/senior-marketing-manager-12-month-fixed-term-contract-parental-leave-cover-chemnitz-sachsen-dresden-sachsen-242552";
    assert_eq!(
        job,
        Posting {
            url: Some(link.to_string()),
            title: "Senior Marketing Manager - 12-month Fixed-Term Contract (Parental Leave Cover)"
                .to_string(),
            company: "Staffbase".to_string(),
            location_text: "Chemnitz, Sachsen; Dresden, Sachsen".to_string(),
            posted_at: Some(1_798_656_930_000),
            source: "arbeitnow",
            board_url: Some(board.to_string()),
            ..Posting::default()
        }
    );
    assert_reads(&text, "About Staffbase\nWe inspire people", &["\n- "]);
    assert_eq!(
        places(&listing)[1..],
        [
            ("Berlin", Workplace::Remote),
            ("Munich", Workplace::Unknown)
        ]
    );
    assert_eq!(listing.postings[1].job_types, []);
    assert_eq!(listing.postings[2].job_types, [JobType::Internship]);
    Ok(())
}

/// Serves page `n` of Arbeitnow with the jobs that `on_page` names, up to the page `last`.
async fn arbeitnow_pages(
    last: usize,
    on_page: fn(usize) -> Vec<usize>,
) -> Result<(Server, Listing), Box<dyn Error>> {
    let whole: Value = serde_json::from_str(&fixture("arbeitnow.json")?)?;
    let server = Server::tls(HOSTS, move |request| {
        let page = request.path.rsplit("page=").next();
        let page: usize = page.and_then(|page| page.parse().ok()).unwrap_or(1);
        let mut body = whole.clone();
        let jobs = on_page(page).into_iter().map(|number| {
            let mut job = whole["data"][0].clone();
            job["url"] = json!(format!("https://www.arbeitnow.com/jobs/{number}"));
            job
        });
        body["data"] = jobs.collect();
        body["meta"]["current_page"] = json!(page);
        body["links"]["next"] = match page < last {
            true => json!("https://elsewhere.example/api"),
            false => json!(null),
        };
        if page > 90 {
            return reply(500, &[], b"");
        }
        ok(&body.to_string())
    })
    .await?;
    let listing = list(ARBEITNOW.0, &server.http()?).await??;
    Ok((server, listing))
}

#[tokio::test]
async fn arbeitnow_is_read_page_by_page_on_its_own_host_to_the_page_that_names_no_next() -> Checked
{
    for (last, on_page, jobs, asked) in [
        (
            3,
            (|page| vec![page * 2, page * 2 + 1]) as fn(usize) -> Vec<usize>,
            6,
            vec!["", "?page=2", "?page=3"],
        ),
        (2, |page| vec![page; 2 - page], 1, vec!["", "?page=2"]),
        (90, |_| vec![7, 8], 2, vec!["", "?page=2"]),
        (90, |_| vec![], 0, vec![""]),
    ] {
        let (server, listing) = arbeitnow_pages(last, on_page).await?;
        let expected = asked.iter().map(|page| format!("{}{page}", ARBEITNOW.1));
        let seen = server.seen();
        let seen = seen
            .iter()
            .map(|request| format!("{}{}", request.host, request.path));
        assert_eq!(
            seen.collect::<Vec<_>>(),
            expected.collect::<Vec<_>>(),
            "{last}"
        );
        assert_eq!(
            (listing.postings.len(), listing.is_complete()),
            (jobs, true),
            "{last}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn arbeitnow_that_breaks_goes_on_from_the_page_it_did_not_get() -> Checked {
    let (server, mut listing) = arbeitnow_pages(92, |page| vec![page]).await?;
    let is_broken = |listing: &Listing| {
        matches!(
            listing.stopped_by,
            Some(SourceError::Status { status: 500, .. })
        )
    };
    assert_eq!(listing.postings.len(), 90);
    assert!(is_broken(&listing), "{:?}", listing.stopped_by);
    let board = Board::find(ARBEITNOW.0)?;
    board.go_on(&mut listing, &server.http()?).await;
    assert!(is_broken(&listing), "{:?}", listing.stopped_by);
    let seen = server.seen();
    let last: Vec<&str> = seen[89..]
        .iter()
        .map(|request| request.path.as_str())
        .collect();
    assert_eq!(
        last,
        [
            "/api/job-board-api?page=90",
            "/api/job-board-api?page=91",
            "/api/job-board-api?page=91"
        ]
    );
    Ok(())
}

#[tokio::test]
async fn hackernews() -> Checked {
    let site = site(&[
        (THREADS, fixture("hackernews-threads.json")?),
        (COMMENTS, fixture("hackernews.json")?),
    ])
    .await?;
    let thread = "https://news.ycombinator.com/item?id=50716606";
    let listing = list(thread, &site.http).await??;
    assert!(listing.is_complete(), "{:?}", listing.stopped_by);
    let (job, text) = first(&listing)?;
    assert_eq!(
        job,
        Posting {
            url: Some("https://news.ycombinator.com/item?id=50848540".to_string()),
            title: "ML Ops Platform Engineer".to_string(),
            company: "SumerSports".to_string(),
            location_text: "Remote (US)".to_string(),
            workplace: Workplace::Remote,
            job_types: vec![JobType::FullTime],
            posted_at: at("2026-12-11T04:21:05Z"),
            posted_text: "2026-12-11T04:21:05Z".to_string(),
            salary_text: "$170-200K + 15% Bonus".to_string(),
            salary: pay(170_000, 200_000, "USD"),
            source: "hackernews",
            board_url: Some(HACKERNEWS.to_string()),
            ..Posting::default()
        }
    );
    assert_reads(
        &text,
        "SumerSports | Remote (US) | ML Ops Platform Engineer",
        &["\nSumerSports is a leading"],
    );
    let jobs: Vec<_> = listing.postings[1..]
        .iter()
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
        jobs,
        [
            (
                "Exponent",
                "Senior Software Engineer, Software Engineer",
                "New York City (Flatiron); HYBRID",
                Workplace::Hybrid
            ),
            (
                "46elks",
                "Linux coder/sysadmin",
                "Uppsala, Sweden; ONSITE",
                Workplace::Onsite
            ),
            (
                "Machina",
                "Software Engineer",
                "San Francisco, CA; ONSITE",
                Workplace::Onsite
            ),
        ]
    );
    let machina = &listing.postings[3].description;
    assert!(
        machina.contains("utm_campaign=swe_jan2027&utm_content=50828100"),
        "{machina}"
    );
    assert_eq!(
        listing.rejected,
        [Rejected {
            job: "Eagle | NYC | ONSITE | Full-time | $200K-$300K + equity".to_string(),
            reason: "its first line names no role".to_string(),
        }]
    );
    Ok(())
}

#[tokio::test]
async fn a_hacker_news_comment_names_its_job_in_its_first_line() -> Checked {
    let whole: Value = serde_json::from_str(&fixture("hackernews.json")?)?;
    for (line, reads) in [
        (
            "Turquoise | Senior Application Security Engineer &amp; Senior Design Engineer | Remote (US only) | Full-time",
            Some((
                "Turquoise",
                "Senior Application Security Engineer & Senior Design Engineer",
                "Remote (US only)",
            )),
        ),
        (
            "Topcalls (https:&#x2F;&#x2F;www.topcalls.ai) | Independent Sales Rep | REMOTE | Contract (1099)",
            Some(("Topcalls", "Independent Sales Rep", "REMOTE")),
        ),
        (
            "Better Stack | https:&#x2F;&#x2F;betterstack.com&#x2F; | Full-stack Engineer | Remote (North America &amp; Europe)",
            Some((
                "Better Stack",
                "Full-stack Engineer",
                "Remote (North America & Europe)",
            )),
        ),
        (
            "Coder | coder.com | Multiple roles | Multiple locations | Full-time",
            Some(("Coder", "Multiple roles", "Multiple locations")),
        ),
        (
            "N26 SE | Sr. and Mid SRE | Berlin, Barcelona| https:&#x2F;&#x2F;www.n26.com | Full-time",
            Some(("N26 SE", "Sr. and Mid SRE", "Berlin, Barcelona")),
        ),
        (
            "Matcha.fm | REMOTE (Worldwide) | Full-time | https:&#x2F;&#x2F;matcha.fm",
            None,
        ),
        (
            "Oscilar.com | Data Scientist, PM| oscilar.com | REMOTE",
            Some(("Oscilar.com", "Data Scientist, PM", "REMOTE")),
        ),
        (
            "Mokarran Industries | Part-time Python developer | REMOTE (US) | Starts around mid-2027",
            Some((
                "Mokarran Industries",
                "Part-time Python developer",
                "REMOTE (US)",
            )),
        ),
        ("SEEKING WORK | Remote | Data Engineer", None),
        ("Full Stack Engineer | Ajax | NYC Onsite", None),
        (" | Engineer | Berlin", None),
        ("APPLICATIONS CLOSED", None),
        ("", None),
    ] {
        let mut body = whole.clone();
        body["hits"] = json!([whole["hits"][0]]);
        body["hits"][0]["comment_text"] = json!(format!("{line}<p>We build things."));
        let site = site(&[
            (THREADS, fixture("hackernews-threads.json")?),
            (COMMENTS, body.to_string()),
        ])
        .await?;
        let listing = list(HACKERNEWS, &site.http).await??;
        let read = listing.postings.first().map(|job| {
            (
                job.company.as_str(),
                job.title.as_str(),
                job.location_text.as_str(),
            )
        });
        assert_eq!(read, reads, "{line}");
        assert_eq!(listing.rejected.len(), usize::from(reads.is_none()));
    }
    Ok(())
}

#[tokio::test]
async fn hacker_news_with_no_thread_of_open_jobs_is_an_error() -> Checked {
    let mut threads: Value = serde_json::from_str(&fixture("hackernews-threads.json")?)?;
    threads["hits"][0]["title"] = json!("Ask HN: Freelancer? Seeking freelancer?");
    threads["hits"][2]["title"] = json!("Ask HN: Freelancer? Seeking freelancer?");
    for body in [threads, json!({ "hits": [] })] {
        let site = site(&[(THREADS, body.to_string())]).await?;
        let listing = list(HACKERNEWS, &site.http).await?;
        assert!(
            matches!(&listing, Err(SourceError::BadReply { reason, .. }) if reason.contains("Who is hiring")),
            "{listing:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_job_of_an_open_board_that_names_no_company_is_not_the_boards_own() -> Checked {
    for ((board, api), name, jobs, first, company) in [
        (REMOTEOK, "remoteok.json", "", 1, "company"),
        (REMOTIVE, "remotive.json", "/jobs", 0, "company_name"),
        (ARBEITNOW, "arbeitnow.json", "/data", 0, "company_name"),
    ] {
        let mut body: Value = serde_json::from_str(&fixture(name)?)?;
        let rows = body.pointer_mut(jobs).ok_or("no jobs in the fixture")?;
        rows[first][company] = json!(" ");
        let site = site(&[(api, body.to_string())]).await?;
        let listing = list(board, &site.http).await??;
        assert_eq!(listing.postings.len(), 2, "{name}");
        assert_eq!(listing.rejected[0].reason, "the company is empty", "{name}");
    }
    Ok(())
}

#[test]
fn only_an_employers_own_board_lists_all_its_jobs() {
    for source in [
        "remoteok",
        "remotive",
        "arbeitnow",
        "hackernews",
        "weworkremotely",
        "rss",
        "xing",
    ] {
        assert!(lists_newest(source), "{source}");
    }
    for source in ["greenhouse", "workday", "teamtailor"] {
        assert!(!lists_newest(source), "{source}");
    }
}
