use serde::Deserialize;
use url::Url;

use crate::board::{
    Address, Page, Pay, Source, jobs, json, path, place_beside, places, section, whole,
};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting, Workplace};
use crate::text::plain;

pub(crate) const SOURCE: Source = Source {
    name: "lever",
    address,
    page: whole,
    read,
    listing_limit: None,
    detail: None,
    unknown_board: None,
    after_company: Some(""),
    lists_newest: false,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    text: String,
    hosted_url: String,
    categories: Option<Categories>,
    country: Option<String>,
    workplace_type: Option<String>,
    created_at: Option<i64>,
    description: Option<String>,
    lists: Option<Vec<Section>>,
    salary_range: Option<Range>,
    salary_description: Option<String>,
    additional: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Categories {
    location: Option<String>,
    commitment: Option<String>,
    all_locations: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Section {
    text: String,
    content: String,
}

#[derive(Deserialize)]
struct Range {
    min: Option<f64>,
    max: Option<f64>,
    currency: Option<String>,
    interval: Option<String>,
}

fn address(url: &Url) -> Option<Address> {
    let region = match url.host_str()? {
        "jobs.lever.co" => "",
        "jobs.eu.lever.co" => "eu.",
        _ => return None,
    };
    let company = path(url).first()?.to_string();
    Some(Address {
        board: format!("https://jobs.{region}lever.co/{company}"),
        api: format!("https://api.{region}lever.co/v0/postings/{company}?mode=json"),
        company,
    })
}

fn read(_address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    Ok(Page {
        jobs: jobs(json(reply)?, ["text", "hostedUrl"], posting),
        ..Page::default()
    })
}

fn posting(job: Job) -> Posting {
    let Categories {
        location,
        commitment,
        all_locations,
    } = job.categories.unwrap_or_default();
    let lists: String = job
        .lists
        .unwrap_or_default()
        .iter()
        .map(|list| section(&list.text, &list.content))
        .collect();
    let parts = [
        job.description,
        Some(lists),
        job.salary_description,
        job.additional,
    ];
    let posting = Posting {
        url: Some(job.hosted_url),
        title: job.text,
        location_text: place_beside(
            places(all_locations.unwrap_or_else(|| location.into_iter().collect())),
            job.country.unwrap_or_default(),
        ),
        workplace: match job.workplace_type.as_deref() {
            Some("remote") => Workplace::Remote,
            Some("hybrid") => Workplace::Hybrid,
            Some("onsite" | "on-site") => Workplace::Onsite,
            _ => Workplace::Unknown,
        },
        job_types: JobType::from_text(&commitment.unwrap_or_default()),
        description: plain(&parts.map(Option::unwrap_or_default).join("<br>")),
        posted_at: job.created_at,
        ..Posting::default()
    };
    match job.salary_range {
        Some(Range {
            min,
            max,
            currency,
            interval,
        }) => Pay {
            min,
            max,
            currency,
            period: interval,
        }
        .add_to(posting),
        None => posting,
    }
}
