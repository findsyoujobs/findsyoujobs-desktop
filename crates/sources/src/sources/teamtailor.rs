use serde::Deserialize;
use url::Url;

use crate::board::{Address, Page, Rejected, Source, place, places, tenant, whole, xml};
use crate::http::{Reply, SourceError};
use crate::posting::{Posting, Workplace};
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "teamtailor",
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
enum Feed {
    #[serde(rename = "rss")]
    Rss { channel: Channel },
}

#[derive(Deserialize)]
struct Channel {
    title: Option<String>,
    #[serde(default)]
    item: Vec<Job>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    title: Option<String>,
    link: Option<String>,
    description: Option<String>,
    pub_date: Option<String>,
    remote_status: Option<String>,
    #[serde(default)]
    locations: Locations,
}

#[derive(Default, Deserialize)]
struct Locations {
    #[serde(default)]
    location: Vec<Location>,
}

#[derive(Deserialize)]
struct Location {
    city: Option<String>,
    country: Option<String>,
}

fn address(url: &Url) -> Option<Address> {
    let company = tenant(url, "teamtailor.com")?.to_string();
    let board = format!("https://{}", url.host_str()?);
    Some(Address {
        api: format!("{board}/jobs.rss"),
        board,
        company,
    })
}

fn read(_address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let Feed::Rss { channel } = xml(reply)?;
    let company = channel.title.unwrap_or_default();
    Ok(Page {
        jobs: channel
            .item
            .into_iter()
            .map(|job| posting(&company, job))
            .collect(),
        ..Page::default()
    })
}

fn posting(company: &str, job: Job) -> Result<Posting, Rejected> {
    let named = job.title.clone().or(job.link.clone()).unwrap_or_default();
    let missing = |field: &str| Rejected {
        job: named.clone(),
        reason: format!("missing field `{field}`"),
    };
    let posted_text = job.pub_date.unwrap_or_default();
    let locations = job.locations.location.into_iter();
    Ok(Posting {
        url: Some(job.link.ok_or_else(|| missing("link"))?),
        title: job.title.ok_or_else(|| missing("title"))?,
        company: company.to_string(),
        location_text: places(locations.map(|at| place(at.city, None, at.country))),
        workplace: match job.remote_status.as_deref() {
            Some("fully") => Workplace::Remote,
            Some("hybrid") => Workplace::Hybrid,
            _ => Workplace::Unknown,
        },
        description: plain(&job.description.unwrap_or_default()),
        posted_at: moment(&posted_text),
        posted_text,
        ..Posting::default()
    })
}
