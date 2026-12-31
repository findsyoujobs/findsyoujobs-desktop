use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::board::{Address, Page, Source, jobs, json, only_workplace, whole};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting};
use crate::text::{plain, unescape};

pub(crate) const SOURCE: Source = Source {
    name: "arbeitnow",
    address,
    page: whole,
    read,
    listing_limit: None,
    detail: None,
    unknown_board: None,
    after_company: None,
    lists_newest: true,
};

#[derive(Deserialize)]
struct Listed {
    data: Vec<Value>,
    links: Links,
    meta: Meta,
}

#[derive(Deserialize)]
struct Links {
    next: Option<String>,
}

#[derive(Deserialize)]
struct Meta {
    current_page: usize,
}

#[derive(Deserialize)]
struct Job {
    title: String,
    url: String,
    company_name: Option<String>,
    location: Option<String>,
    remote: Option<bool>,
    job_types: Option<Vec<String>>,
    created_at: Option<i64>,
    description: Option<String>,
}

fn address(url: &Url) -> Option<Address> {
    let board = "https://www.arbeitnow.com";
    let is_own = ["arbeitnow.com", "www.arbeitnow.com"].contains(&url.host_str()?);
    is_own.then(|| Address {
        board: board.to_string(),
        api: format!("{board}/api/job-board-api"),
        company: String::new(),
    })
}

fn read(address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let listed: Listed = json(reply)?;
    let is_last = listed.data.is_empty() || listed.links.next.is_none();
    Ok(Page {
        jobs: jobs(listed.data, ["title", "url"], posting),
        next: (!is_last).then(|| format!("{}?page={}", address.api, listed.meta.current_page + 1)),
        ..Page::default()
    })
}

fn posting(job: Job) -> Posting {
    Posting {
        url: Some(job.url),
        title: job.title,
        company: job.company_name.unwrap_or_default(),
        location_text: job.location.unwrap_or_default(),
        workplace: only_workplace(job.remote == Some(true), false, false),
        job_types: JobType::from_text(&job.job_types.unwrap_or_default().join(", ")),
        description: plain(&unescape(&job.description.unwrap_or_default())),
        posted_at: job.created_at.map(|seconds| seconds * 1_000),
        ..Posting::default()
    }
}
