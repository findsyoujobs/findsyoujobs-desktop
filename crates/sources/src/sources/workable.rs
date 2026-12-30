use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::board::{Address, Page, Source, jobs, json, only_workplace, path, place, places, whole};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting};
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "workable",
    address,
    page: whole,
    read,
    listing_limit: None,
    detail: None,
    unknown_board: None,
    after_company: None,
    lists_newest: false,
};

#[derive(Deserialize)]
struct Listed {
    name: Option<String>,
    jobs: Vec<Value>,
}

#[derive(Deserialize)]
struct Job {
    title: String,
    url: String,
    locations: Option<Vec<Location>>,
    telecommuting: Option<bool>,
    employment_type: Option<String>,
    published_on: Option<String>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct Location {
    city: Option<String>,
    region: Option<String>,
    country: Option<String>,
}

fn address(url: &Url) -> Option<Address> {
    if url.host_str() != Some("apply.workable.com") {
        return None;
    }
    let company = path(url).first().filter(|part| **part != "j")?.to_string();
    Some(Address {
        board: format!("https://apply.workable.com/{company}"),
        api: format!("https://apply.workable.com/api/v1/widget/accounts/{company}?details=true"),
        company,
    })
}

fn read(_address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let listed: Listed = json(reply)?;
    let company = listed.name.unwrap_or_default();
    let posting = |job: Job| {
        let posted_text = job.published_on.unwrap_or_default();
        let locations = job.locations.unwrap_or_default().into_iter();
        Posting {
            url: Some(job.url),
            title: job.title,
            company: company.clone(),
            location_text: places(locations.map(|at| place(at.city, at.region, at.country))),
            workplace: only_workplace(job.telecommuting == Some(true), false, false),
            job_types: JobType::from_text(&job.employment_type.unwrap_or_default()),
            description: plain(&job.description.unwrap_or_default()),
            posted_at: moment(&posted_text),
            posted_text,
            ..Posting::default()
        }
    };
    Ok(Page {
        jobs: jobs(listed.jobs, ["title", "url"], posting),
        ..Page::default()
    })
}
