use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::board::{Address, Page, Source, jobs, json, path, whole};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting, Workplace};
use crate::salary::{Salary, pattern};
use crate::text::{moment, plain, unescape};

pub(crate) const SOURCE: Source = Source {
    name: "greenhouse",
    address,
    page: whole,
    read,
    listing_limit: None,
    detail: None,
    unknown_board: None,
    after_company: None,
};

#[derive(Deserialize)]
struct Listed {
    jobs: Vec<Value>,
}

#[derive(Deserialize)]
struct Job {
    title: String,
    absolute_url: String,
    company_name: Option<String>,
    location: Option<Location>,
    content: Option<String>,
    first_published: Option<String>,
    metadata: Option<Vec<Field>>,
}

#[derive(Deserialize)]
struct Location {
    name: Option<String>,
}

#[derive(Deserialize)]
struct Field {
    name: String,
    value: Value,
}

static PAY: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r#"<div class="title">([^<]*)</div><div class="pay-range">(.*?)</div>"#)
});

fn address(url: &Url) -> Option<Address> {
    let region = match url.host_str()? {
        "boards.greenhouse.io" | "job-boards.greenhouse.io" => "",
        "boards.eu.greenhouse.io" | "job-boards.eu.greenhouse.io" => "eu.",
        _ => return None,
    };
    let company = match path(url)[..] {
        ["embed", ..] => {
            let (_, name) = url.query_pairs().find(|(field, _)| field == "for")?;
            let is_name = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
            Some(name.into_owned()).filter(|name| !name.is_empty() && name.chars().all(is_name))?
        }
        [company, ..] => company.to_string(),
        [] => return None,
    };
    Some(Address {
        board: format!("https://boards.{region}greenhouse.io/{company}"),
        api: format!("https://boards-api.greenhouse.io/v1/boards/{company}/jobs?content=true"),
        company,
    })
}

fn read(_address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let listed: Listed = json(reply)?;
    Ok(Page {
        jobs: jobs(listed.jobs, ["title", "absolute_url"], posting),
        total: None,
    })
}

fn posting(job: Job) -> Posting {
    let fields = job.metadata.unwrap_or_default();
    let html = unescape(job.content.as_deref().unwrap_or_default()).into_owned();
    let pay: Vec<String> = PAY
        .captures_iter(&html)
        .map(|pay| format!("{} {}", plain(&pay[1]), plain(&pay[2])))
        .collect();
    let salary_text = pay.join("; ");
    let posted_text = job.first_published.unwrap_or_default();
    Posting {
        url: Some(job.absolute_url),
        title: job.title,
        company: job.company_name.unwrap_or_default(),
        location_text: job
            .location
            .and_then(|location| location.name)
            .unwrap_or_default(),
        workplace: stated_workplace(&fields),
        job_types: stated_job_types(&fields),
        description: plain(&html),
        posted_at: moment(&posted_text),
        posted_text,
        salary: Salary::from_text(&salary_text),
        salary_text,
        ..Posting::default()
    }
}

fn stated_job_types(fields: &[Field]) -> Vec<JobType> {
    fields
        .iter()
        .filter(|field| {
            ["employment type", "job type", "time type"]
                .iter()
                .any(|name| field.name.to_lowercase().contains(name))
        })
        .filter_map(|field| field.value.as_str())
        .map(JobType::from_text)
        .find(|named| !named.is_empty())
        .unwrap_or_default()
}

fn stated_workplace(fields: &[Field]) -> Workplace {
    fields
        .iter()
        .filter(|field| {
            ["location", "workplace", "remote"]
                .iter()
                .any(|word| field.name.to_lowercase().contains(word))
        })
        .filter_map(|field| field.value.as_str())
        .map(|value| Workplace::from_text(value, ""))
        .find(|workplace| *workplace != Workplace::Unknown)
        .unwrap_or_default()
}
