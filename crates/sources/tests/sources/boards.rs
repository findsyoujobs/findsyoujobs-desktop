use std::collections::HashMap;
use std::error::Error;
use std::time::Duration;

use findsyoujobs_sources::board::{Board, Listing};
use findsyoujobs_sources::http::{Http, SourceError};
use findsyoujobs_sources::posting::{Posting, Workplace};
use findsyoujobs_sources::salary::Salary;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::server::{Server, ok, reply};
use crate::{Checked, within};

pub const HOSTS: &[&str] = &[
    "boards-api.greenhouse.io",
    "boards-api.eu.greenhouse.io",
    "api.smartrecruiters.com",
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

fn at(text: &str) -> Option<i64> {
    OffsetDateTime::parse(text, &Rfc3339)
        .ok()
        .map(|moment| moment.unix_timestamp() * 1000)
}

fn pay(min: i64, max: i64, currency: &str) -> Option<Salary> {
    Some(Salary {
        min: Some(min),
        max: Some(max),
        currency: Some(currency.to_string()),
    })
}

fn assert_reads(description: &str, start: &str, inside: &[&str]) {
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
