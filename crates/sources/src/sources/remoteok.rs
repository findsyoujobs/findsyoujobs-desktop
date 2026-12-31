use std::mem;

use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::board::{Address, Page, Pay, Source, jobs, json, remote_from, whole};
use crate::http::{Reply, SourceError};
use crate::posting::{Posting, Workplace};
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "remoteok",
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
struct Job {
    position: String,
    url: String,
    company: Option<String>,
    location: Option<String>,
    date: Option<String>,
    description: Option<String>,
    salary_min: Option<f64>,
    salary_max: Option<f64>,
}

fn address(url: &Url) -> Option<Address> {
    (url.host_str() == Some("remoteok.com")).then(|| Address {
        board: "https://remoteok.com".to_string(),
        api: "https://remoteok.com/api".to_string(),
        company: String::new(),
    })
}

fn read(_address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let mut rows: Vec<Value> = json(reply)?;
    rows.retain(|row| row.get("legal").is_none());
    Ok(Page {
        jobs: jobs(rows, ["position", "url"], posting),
        ..Page::default()
    })
}

fn posting(job: Job) -> Posting {
    let stated = |amount: Option<f64>| amount.filter(|amount| *amount > 0.0);
    let posted_text = job.date.unwrap_or_default();
    Pay {
        min: stated(job.salary_min),
        max: stated(job.salary_max),
        currency: Some("USD".to_string()),
        period: Some("year".to_string()),
    }
    .add_to(Posting {
        url: Some(job.url),
        title: repaired(&job.position),
        company: repaired(&job.company.unwrap_or_default()),
        location_text: remote_from(job.location),
        workplace: Workplace::Remote,
        description: plain(&repaired(&job.description.unwrap_or_default())),
        posted_at: moment(&posted_text),
        posted_text,
        ..Posting::default()
    })
}

/// The text with its letters put back. The API sends each byte of a letter outside ASCII as a letter of its own, so
/// "’" arrives as "â\u{80}\u{99}".
fn repaired(text: &str) -> String {
    let mut whole = String::with_capacity(text.len());
    let mut bytes = Vec::new();
    for letter in text.chars().map(Some).chain([None]) {
        match letter.map(|letter| (letter, u8::try_from(letter))) {
            Some((_, Ok(byte))) if !byte.is_ascii() => bytes.push(byte),
            other => {
                match String::from_utf8(mem::take(&mut bytes)) {
                    Ok(letters) => whole.push_str(&letters),
                    Err(own) => whole.extend(own.as_bytes().iter().map(|byte| char::from(*byte))),
                }
                whole.extend(other.map(|(letter, _)| letter));
            }
        }
    }
    whole
}
