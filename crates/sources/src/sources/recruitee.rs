use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::board::{
    Address, Page, Pay, Source, jobs, json, only_workplace, place, places, tenant, whole,
};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting};
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "recruitee",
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
    offers: Vec<Value>,
}

#[derive(Deserialize)]
struct Job {
    title: String,
    careers_url: String,
    company_name: Option<String>,
    locations: Option<Vec<Location>>,
    remote: Option<bool>,
    hybrid: Option<bool>,
    on_site: Option<bool>,
    employment_type_code: Option<String>,
    salary: Option<Range>,
    published_at: Option<String>,
    description: Option<String>,
    requirements: Option<String>,
}

#[derive(Deserialize)]
struct Location {
    city: Option<String>,
    state: Option<String>,
    country: Option<String>,
}

#[derive(Deserialize)]
struct Range {
    min: Option<String>,
    max: Option<String>,
    currency: Option<String>,
    period: Option<String>,
}

fn address(url: &Url) -> Option<Address> {
    let company = tenant(url, "recruitee.com")?.to_string();
    let board = format!("https://{}", url.host_str()?);
    Some(Address {
        api: format!("{board}/api/offers/"),
        board,
        company,
    })
}

fn read(_address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let listed: Listed = json(reply)?;
    Ok(Page {
        jobs: jobs(listed.offers, ["title", "careers_url"], posting),
        ..Page::default()
    })
}

fn posting(job: Job) -> Posting {
    let posted_text = job.published_at.unwrap_or_default();
    let locations = job.locations.unwrap_or_default().into_iter();
    let posting = Posting {
        url: Some(job.careers_url),
        title: job.title,
        company: job.company_name.unwrap_or_default(),
        location_text: places(locations.map(|at| place(at.city, at.state, at.country))),
        workplace: only_workplace(
            job.remote == Some(true),
            job.hybrid == Some(true),
            job.on_site == Some(true),
        ),
        job_types: JobType::from_text(&job.employment_type_code.unwrap_or_default()),
        description: plain(
            &[job.description, job.requirements]
                .map(Option::unwrap_or_default)
                .join("<br>"),
        ),
        posted_at: moment(&posted_text),
        posted_text,
        ..Posting::default()
    };
    let amount = |text: Option<String>| text?.parse().ok();
    match job.salary {
        Some(Range {
            min,
            max,
            currency,
            period,
        }) => Pay {
            min: amount(min),
            max: amount(max),
            currency,
            period,
        }
        .add_to(posting),
        None => posting,
    }
}
