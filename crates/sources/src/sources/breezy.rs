use serde::Deserialize;
use url::Url;

use crate::board::{Address, Detail, Page, Source, bad_reply, jobs, json, places, tenant, whole};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting, Workplace};
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "breezy",
    address,
    page: whole,
    read,
    listing_limit: None,
    detail: Some(Detail {
        address: job_address,
        read: read_job,
    }),
    unknown_board: None,
    after_company: None,
    lists_newest: false,
};

#[derive(Deserialize)]
struct Job {
    name: String,
    url: String,
    published_date: Option<String>,
    #[serde(rename = "type")]
    job_type: Option<Named>,
    company: Option<Company>,
    location: Option<Location>,
    locations: Option<Vec<Location>>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct Company {
    name: Option<String>,
}

#[derive(Deserialize)]
struct Location {
    name: Option<String>,
    remote_details: Option<Remote>,
}

#[derive(Deserialize)]
struct Remote {
    value: String,
}

/// The block of a job page that describes the job to search engines: <https://schema.org/JobPosting>.
#[derive(Deserialize)]
struct Described {
    description: String,
}

fn address(url: &Url) -> Option<Address> {
    let company = tenant(url, "breezy.hr")?.to_string();
    let board = format!("https://{}", url.host_str()?);
    Some(Address {
        api: format!("{board}/json"),
        board,
        company,
    })
}

fn read(_address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    Ok(Page {
        jobs: jobs(json(reply)?, ["name", "url"], posting),
        ..Page::default()
    })
}

fn posting(job: Job) -> Posting {
    let posted_text = job.published_date.unwrap_or_default();
    let remote = job.location.and_then(|location| location.remote_details);
    Posting {
        url: Some(job.url),
        title: job.name,
        company: job
            .company
            .and_then(|company| company.name)
            .unwrap_or_default(),
        location_text: places(
            job.locations
                .unwrap_or_default()
                .into_iter()
                .filter_map(|location| location.name),
        ),
        workplace: match remote.as_ref().map(|remote| remote.value.as_str()) {
            Some("remote" | "remote-location") => Workplace::Remote,
            Some("hybrid") => Workplace::Hybrid,
            _ => Workplace::Unknown,
        },
        job_types: job
            .job_type
            .map_or_else(Vec::new, |job_type| JobType::from_text(&job_type.name)),
        posted_at: moment(&posted_text),
        posted_text,
        ..Posting::default()
    }
}

fn job_address(address: &Address, link: &str) -> Option<String> {
    let job = link.strip_prefix(&address.board)?;
    job.starts_with("/p/").then(|| link.to_string())
}

fn read_job(reply: &Reply, posting: Posting) -> Result<Posting, SourceError> {
    let block = reply
        .body
        .split_once("application/ld+json")
        .and_then(|(_, after)| after.split_once('>'))
        .and_then(|(_, after)| after.split_once("</script>"))
        .map(|(block, _)| block)
        .ok_or_else(|| bad_reply(reply, "the page has no job description block"))?;
    let job: Described = serde_json::from_str(block).map_err(|broken| bad_reply(reply, broken))?;
    Ok(Posting {
        description: plain(&job.description),
        ..posting
    })
}
