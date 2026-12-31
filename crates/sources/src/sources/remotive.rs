use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::board::{Address, Page, Source, jobs, json, remote_from, whole};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting, Workplace};
use crate::salary::Salary;
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "remotive",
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
struct Listed {
    jobs: Vec<Value>,
}

#[derive(Deserialize)]
struct Job {
    title: String,
    url: String,
    company_name: Option<String>,
    candidate_required_location: Option<String>,
    job_type: Option<String>,
    publication_date: Option<String>,
    salary: Option<String>,
    description: Option<String>,
}

fn address(url: &Url) -> Option<Address> {
    (url.host_str() == Some("remotive.com")).then(|| Address {
        board: "https://remotive.com".to_string(),
        api: "https://remotive.com/api/remote-jobs".to_string(),
        company: String::new(),
    })
}

fn read(_address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let listed: Listed = json(reply)?;
    Ok(Page {
        jobs: jobs(listed.jobs, ["title", "url"], posting),
        ..Page::default()
    })
}

fn posting(job: Job) -> Posting {
    let posted_text = job.publication_date.unwrap_or_default();
    let salary_text = job.salary.unwrap_or_default();
    Posting {
        url: Some(job.url),
        title: job.title,
        company: job.company_name.unwrap_or_default(),
        location_text: remote_from(job.candidate_required_location),
        workplace: Workplace::Remote,
        job_types: JobType::from_text(&job.job_type.unwrap_or_default()),
        description: plain(&job.description.unwrap_or_default()),
        posted_at: moment(&posted_text),
        posted_text,
        salary: Salary::from_text(&salary_text),
        salary_text,
        ..Posting::default()
    }
}
