use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::board::{Address, Page, Source, jobs, json, path, places, whole};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting, Workplace};
use crate::salary::{Period, Salary};
use crate::text::{moment, plain};

pub(crate) const SOURCE: Source = Source {
    name: "ashby",
    address,
    page: whole,
    read,
    listing_limit: None,
    detail: None,
    unknown_board: None,
    after_company: Some(" Jobs"),
};

#[derive(Deserialize)]
struct Listed {
    jobs: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    title: String,
    job_url: String,
    location: Option<String>,
    secondary_locations: Option<Vec<Location>>,
    workplace_type: Option<String>,
    employment_type: Option<String>,
    published_at: Option<String>,
    description_html: Option<String>,
    compensation: Option<Compensation>,
}

#[derive(Deserialize)]
struct Location {
    location: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Compensation {
    scrapeable_compensation_salary_summary: Option<String>,
    summary_components: Option<Vec<Component>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Component {
    compensation_type: String,
    interval: String,
    currency_code: Option<String>,
    min_value: Option<f64>,
    max_value: Option<f64>,
}

fn address(url: &Url) -> Option<Address> {
    if url.host_str() != Some("jobs.ashbyhq.com") {
        return None;
    }
    let company = path(url).first()?.to_string();
    Some(Address {
        board: format!("https://jobs.ashbyhq.com/{company}"),
        api: format!(
            "https://api.ashbyhq.com/posting-api/job-board/{company}?includeCompensation=true"
        ),
        company,
    })
}

fn read(_address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let listed: Listed = json(reply)?;
    Ok(Page {
        jobs: jobs(listed.jobs, ["title", "jobUrl"], posting),
        total: None,
    })
}

fn posting(job: Job) -> Posting {
    let (salary_text, pay) = job.compensation.map_or((None, None), |pay| {
        (
            pay.scrapeable_compensation_salary_summary,
            pay.summary_components,
        )
    });
    let salaries = pay
        .unwrap_or_default()
        .into_iter()
        .filter(|pay| pay.compensation_type == "Salary");
    let salaries = salaries.filter_map(|pay| {
        Salary::yearly(
            pay.min_value,
            pay.max_value,
            pay.currency_code.as_deref(),
            Period::named(&pay.interval)?,
        )
    });
    let others = job
        .secondary_locations
        .unwrap_or_default()
        .into_iter()
        .map(|other| other.location);
    let posted_text = job.published_at.unwrap_or_default();
    Posting {
        url: Some(job.job_url),
        title: job.title,
        location_text: places(job.location.into_iter().chain(others)),
        workplace: match job.workplace_type.as_deref() {
            Some("Remote") => Workplace::Remote,
            Some("Hybrid") => Workplace::Hybrid,
            Some("OnSite") => Workplace::Onsite,
            _ => Workplace::Unknown,
        },
        job_types: JobType::from_text(&job.employment_type.unwrap_or_default()),
        description: plain(&job.description_html.unwrap_or_default()),
        posted_at: moment(&posted_text),
        posted_text,
        salary_text: salary_text.unwrap_or_default(),
        salary: Salary::widest(salaries.collect()),
        ..Posting::default()
    }
}
