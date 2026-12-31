use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::board::{
    self, Address, Detail, PERHAPS_MORE, Page, Request, Source, jobs, path, place, places,
};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting};
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "workday",
    address,
    page,
    read,
    listing_limit: Some(2000),
    detail: Some(Detail {
        address: job_address,
        read: read_job,
    }),
    unknown_board: None,
    after_company: None,
    lists_newest: false,
};
const PAGE: usize = 20;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    total: usize,
    job_postings: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    title: String,
    external_path: String,
    locations_text: Option<String>,
    posted_on: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Whole {
    job_posting_info: Info,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    job_description: String,
    location: Option<String>,
    additional_locations: Option<Vec<String>>,
    country: Option<Country>,
    start_date: Option<String>,
    time_type: Option<String>,
}

#[derive(Deserialize)]
struct Country {
    descriptor: String,
}

fn address(url: &Url) -> Option<Address> {
    let host = url.host_str()?;
    let (company, server) = host.strip_suffix(".myworkdayjobs.com")?.split_once(".wd")?;
    let path = path(url);
    let is_locale = |part: &&&str| part.len() == 5 && part.as_bytes()[2] == b'-';
    let site = path.get(usize::from(path.first().filter(is_locale).is_some()))?;
    if *site == "wday" || !server.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    Some(Address {
        board: format!("https://{host}/{site}"),
        api: format!("https://{host}/wday/cxs/{company}/{site}"),
        company: company.to_string(),
    })
}

fn page(address: &Address, start: usize) -> Request {
    let body = json!({"limit": PAGE, "offset": start, "searchText": "", "appliedFacets": {}});
    Request::Post(format!("{}/jobs", address.api), body)
}

fn read(address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let listed: Listed = board::json(reply)?;
    let posting = |job: Job| Posting {
        url: Some(format!("{}{}", address.board, job.external_path)),
        title: job.title,
        location_text: match job.locations_text.filter(|text| !text.trim().is_empty()) {
            Some(text) if !is_number_of_places(&text) => text,
            count => with_others(linked_place(&job.external_path), count),
        },
        posted_text: job.posted_on.unwrap_or_default(),
        ..Posting::default()
    };
    Ok(Page {
        jobs: jobs(listed.job_postings, ["title", "externalPath"], posting),
        total: Some(listed.total),
        next: None,
    })
}

/// The place that a job's link names, as "San Francisco, CA" in "/job/San-Francisco--CA/Pilot_1". Workday writes the
/// first place of a job there.
fn linked_place(path: &str) -> Option<String> {
    let (place, _) = path.strip_prefix("/job/")?.split_once('/')?;
    let parts = place.split("---").map(|part| part.replace("--", ", "));
    let parts: Vec<String> = parts.map(|part| part.replace(['-', '_'], " ")).collect();
    Some(parts.join(" - "))
}

/// The place of a link, with the words that say how many places the job has. No link proves that it has only 1.
fn with_others(place: Option<String>, count: Option<String>) -> String {
    let others = count.unwrap_or_else(|| PERHAPS_MORE.to_string());
    place.map_or_else(String::new, |place| places([place, others]))
}

fn is_number_of_places(text: &str) -> bool {
    text.strip_suffix(" Locations")
        .is_some_and(|count| count.parse::<u32>().is_ok())
}

fn job_address(address: &Address, link: &str) -> Option<String> {
    let job = link
        .strip_prefix(&address.board)
        .filter(|job| job.starts_with("/job/"))?;
    Some(format!("{}{job}", address.api))
}

fn read_job(reply: &Reply, posting: Posting) -> Result<Posting, SourceError> {
    let info = board::json::<Whole>(reply)?.job_posting_info;
    let location = info.location.unwrap_or(posting.location_text);
    let country = info.country.map(|country| country.descriptor);
    let country = country.filter(|country| !location.contains(country));
    let more = info.additional_locations.unwrap_or_default();
    Ok(Posting {
        description: plain(&info.job_description),
        location_text: places(
            [place(Some(location), None, country)]
                .into_iter()
                .chain(more),
        ),
        posted_at: moment(&info.start_date.unwrap_or_default()),
        job_types: JobType::from_text(&info.time_type.unwrap_or_default()),
        ..posting
    })
}
