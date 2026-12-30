use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::board::{
    Address, Detail, Page, Pay, Request, Source, jobs, json, only_workplace, path, section,
};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting};
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "smartrecruiters",
    address,
    page,
    read,
    listing_limit: None,
    detail: Some(Detail {
        address: job_address,
        read: read_job,
    }),
    unknown_board: Some("https://jobs.smartrecruiters.com/"),
    after_company: None,
    lists_newest: false,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    total_found: usize,
    content: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    id: String,
    name: String,
    company: Option<Company>,
    released_date: Option<String>,
    location: Option<Location>,
    type_of_employment: Option<Employment>,
}

#[derive(Deserialize)]
struct Employment {
    label: Option<String>,
}

#[derive(Deserialize)]
struct Company {
    name: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Location {
    full_location: Option<String>,
    remote: Option<bool>,
    hybrid: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Whole {
    job_ad: Ad,
    compensation: Option<Compensation>,
}

#[derive(Deserialize)]
struct Ad {
    sections: Sections,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sections {
    company_description: Option<Section>,
    job_description: Option<Section>,
    qualifications: Option<Section>,
    additional_information: Option<Section>,
}

#[derive(Deserialize)]
struct Section {
    title: Option<String>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct Compensation {
    min: Option<f64>,
    max: Option<f64>,
    currency: Option<String>,
    period: Option<String>,
}

fn address(url: &Url) -> Option<Address> {
    if !matches!(
        url.host_str()?,
        "jobs.smartrecruiters.com" | "careers.smartrecruiters.com"
    ) {
        return None;
    }
    let company = path(url).first()?.to_string();
    Some(Address {
        board: format!("https://jobs.smartrecruiters.com/{company}"),
        api: format!("https://api.smartrecruiters.com/v1/companies/{company}/postings"),
        company,
    })
}

fn page(address: &Address, start: usize) -> Request {
    Request::Get(format!("{}?limit=100&offset={start}", address.api))
}

fn read(address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let listed: Listed = json(reply)?;
    let posting = |job: Job| {
        let location = job.location.unwrap_or_default();
        let posted_text = job.released_date.unwrap_or_default();
        Posting {
            url: Some(format!("{}/{}", address.board, job.id)),
            title: job.name,
            company: job
                .company
                .and_then(|company| company.name)
                .unwrap_or_default(),
            location_text: without_gaps(&location.full_location.unwrap_or_default()),
            workplace: only_workplace(
                location.remote == Some(true),
                location.hybrid == Some(true),
                false,
            ),
            job_types: job
                .type_of_employment
                .and_then(|kind| kind.label)
                .map_or_else(Vec::new, |kind| JobType::from_text(&kind)),
            posted_at: moment(&posted_text),
            posted_text,
            ..Posting::default()
        }
    };
    Ok(Page {
        jobs: jobs(listed.content, ["name", "id"], posting),
        total: Some(listed.total_found),
        next: None,
    })
}

fn without_gaps(place: &str) -> String {
    place
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<&str>>()
        .join(", ")
}

fn job_address(address: &Address, link: &str) -> Option<String> {
    let id = link.strip_prefix(&address.board)?.strip_prefix('/')?;
    Some(format!("{}/{id}", address.api))
}

fn read_job(reply: &Reply, posting: Posting) -> Result<Posting, SourceError> {
    let job: Whole = json(reply)?;
    let sections = job.job_ad.sections;
    let ad: String = [
        sections.company_description,
        sections.job_description,
        sections.qualifications,
        sections.additional_information,
    ]
    .into_iter()
    .flatten()
    .map(|part| {
        section(
            &part.title.unwrap_or_default(),
            &part.text.unwrap_or_default(),
        )
    })
    .collect();
    let posting = Posting {
        description: plain(&ad),
        ..posting
    };
    Ok(match job.compensation {
        Some(Compensation {
            min,
            max,
            currency,
            period,
        }) => Pay {
            min,
            max,
            currency,
            period,
        }
        .add_to(posting),
        None => posting,
    })
}
