use serde::Deserialize;
use url::Url;

use crate::board::{Address, Page, Rejected, Source, places, section, tenant, whole, xml};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting};
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "personio",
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
    #[serde(rename = "workzag-jobs")]
    Jobs(Jobs),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Jobs {
    #[serde(default)]
    position: Vec<Job>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    id: Option<String>,
    name: Option<String>,
    subcompany: Option<String>,
    office: Option<String>,
    #[serde(default)]
    additional_offices: Offices,
    #[serde(default)]
    job_descriptions: Descriptions,
    created_at: Option<String>,
    employment_type: Option<String>,
    schedule: Option<String>,
}

#[derive(Default, Deserialize)]
struct Offices {
    #[serde(default)]
    office: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Descriptions {
    #[serde(default)]
    job_description: Vec<Description>,
}

#[derive(Deserialize)]
struct Description {
    name: Option<String>,
    value: Option<String>,
}

fn address(url: &Url) -> Option<Address> {
    let company = tenant(url, "jobs.personio.de")
        .or_else(|| tenant(url, "jobs.personio.com"))?
        .to_string();
    let board = format!("https://{}", url.host_str()?);
    Some(Address {
        api: format!("{board}/xml"),
        board,
        company,
    })
}

fn read(address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let Feed::Jobs(feed) = xml(reply)?;
    Ok(Page {
        jobs: feed
            .position
            .into_iter()
            .map(|job| posting(address, job))
            .collect(),
        ..Page::default()
    })
}

fn posting(address: &Address, job: Job) -> Result<Posting, Rejected> {
    let named = job.name.clone().or(job.id.clone()).unwrap_or_default();
    let missing = |field: &str| Rejected {
        job: named.clone(),
        reason: format!("missing field `{field}`"),
    };
    let posted_text = job.created_at.unwrap_or_default();
    let sections = job.job_descriptions.job_description.into_iter();
    let ad: String = sections
        .map(|part| {
            section(
                &part.name.unwrap_or_default(),
                &part.value.unwrap_or_default(),
            )
        })
        .collect();
    let hired = [job.employment_type, job.schedule].map(Option::unwrap_or_default);
    Ok(Posting {
        url: Some(format!(
            "{}/job/{}",
            address.board,
            job.id.ok_or_else(|| missing("id"))?
        )),
        title: job.name.ok_or_else(|| missing("name"))?,
        company: job.subcompany.unwrap_or_default(),
        location_text: places(job.office.into_iter().chain(job.additional_offices.office)),
        job_types: JobType::from_text(&hired.join(" ")),
        description: plain(&ad),
        posted_at: moment(&posted_text),
        posted_text,
        ..Posting::default()
    })
}
