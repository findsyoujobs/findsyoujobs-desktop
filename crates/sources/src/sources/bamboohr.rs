use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::board::{Address, Detail, Page, Source, jobs, json, place, tenant, whole};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting, Workplace};
use crate::salary::Salary;
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "bamboohr",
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
struct Listed {
    result: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    id: String,
    job_opening_name: String,
    location: Option<Location>,
    location_type: Option<String>,
    employment_status_label: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Location {
    city: Option<String>,
    state: Option<String>,
    address_country: Option<String>,
}

impl Location {
    fn text(self) -> String {
        place(self.city, self.state, self.address_country)
    }
}

#[derive(Deserialize)]
struct Whole {
    result: Opened,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Opened {
    job_opening: Opening,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Opening {
    description: String,
    location: Option<Location>,
    compensation: Option<String>,
    date_posted: Option<String>,
}

fn address(url: &Url) -> Option<Address> {
    let company = tenant(url, "bamboohr.com")?.to_string();
    let board = format!("https://{}", url.host_str()?);
    Some(Address {
        api: format!("{board}/careers/list"),
        board,
        company,
    })
}

fn read(address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    if reply.url.host_str() == Some("www.bamboohr.com") {
        return Err(SourceError::BoardClosed {
            url: address.board.clone(),
        });
    }
    let listed: Listed = json(reply)?;
    let posting = |job: Job| Posting {
        url: Some(format!("{}/careers/{}", address.board, job.id)),
        title: job.job_opening_name,
        location_text: job.location.unwrap_or_default().text(),
        workplace: match job.location_type.as_deref() {
            Some("0") => Workplace::Onsite,
            Some("1") => Workplace::Remote,
            Some("2") => Workplace::Hybrid,
            _ => Workplace::Unknown,
        },
        job_types: JobType::from_text(&job.employment_status_label.unwrap_or_default()),
        ..Posting::default()
    };
    Ok(Page {
        jobs: jobs(listed.result, ["jobOpeningName", "id"], posting),
        ..Page::default()
    })
}

fn job_address(address: &Address, link: &str) -> Option<String> {
    let id = link
        .strip_prefix(&address.board)?
        .strip_prefix("/careers/")?;
    Some(format!("{}/careers/{id}/detail", address.board))
}

fn read_job(reply: &Reply, posting: Posting) -> Result<Posting, SourceError> {
    let job = json::<Whole>(reply)?.result.job_opening;
    let location_text = job.location.unwrap_or_default().text();
    let posted_text = job.date_posted.unwrap_or_default();
    let salary_text = job.compensation.unwrap_or_default();
    Ok(Posting {
        description: plain(&job.description),
        location_text: if location_text.is_empty() {
            posting.location_text
        } else {
            location_text
        },
        posted_at: moment(&posted_text),
        posted_text,
        salary: Salary::from_text(&salary_text),
        salary_text,
        ..posting
    })
}
