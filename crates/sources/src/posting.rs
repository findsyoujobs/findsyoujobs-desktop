use serde::{Deserialize, Serialize};

use crate::salary::Salary;
use crate::words::words;

/// Where the work happens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Workplace {
    Remote,
    Hybrid,
    Onsite,
    #[default]
    Unknown,
}

impl Workplace {
    /// The workplace a posting's own words name, for a source with no field for it.
    ///
    /// The location decides, then a part of the title that says nothing else, such as "(Remote)". A title such as
    /// "Remote Sensing Engineer" names a skill. A text that names 2 workplaces names none.
    pub fn from_text(location: &str, title: &str) -> Workplace {
        let place = words(location, &[]);
        let mut named = every_workplace(&place);
        if named.is_empty() {
            named = title
                .split([
                    '(', ')', '[', ']', '|', ',', '/', ':', '\u{2013}', '\u{2014}',
                ])
                .flat_map(|part| part.split(" - "))
                .map(|part| words(part, &[]))
                .filter(|part| {
                    part.iter()
                        .all(|word| WORKPLACE_WORDS.contains(&word.as_str()))
                })
                .flat_map(|part| every_workplace(&part))
                .collect();
        }
        named.dedup();
        match named[..] {
            [only] => only,
            _ => Workplace::Unknown,
        }
    }
}

/// How the work is hired.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JobType {
    FullTime,
    PartTime,
    Contract,
    Temporary,
    Internship,
    Volunteer,
    PerDiem,
    Other,
}

impl JobType {
    /// The job types a source's own words name, such as "Full-time" or `fulltime_permanent`.
    ///
    /// A full-time internship is an internship, so the hours count only when the text names nothing else.
    pub fn from_text(text: &str) -> Vec<JobType> {
        let text = words(text, &[]);
        let mut named: Vec<JobType> = Vec::new();
        for (phrase, job_type) in JOB_TYPES {
            let is_named = text
                .windows(phrase.len())
                .any(|run| run.iter().eq(phrase.iter()));
            if is_named && !named.contains(job_type) {
                named.push(*job_type);
            }
        }
        let is_hours =
            |job_type: &JobType| [JobType::FullTime, JobType::PartTime].contains(job_type);
        if !named.iter().all(is_hours) {
            named.retain(|job_type| !is_hours(job_type));
        }
        named
    }
}

const JOB_TYPES: &[(&[&str], JobType)] = &[
    (&["fulltime"], JobType::FullTime),
    (&["full", "time"], JobType::FullTime),
    (&["vollzeit"], JobType::FullTime),
    (&["parttime"], JobType::PartTime),
    (&["part", "time"], JobType::PartTime),
    (&["teilzeit"], JobType::PartTime),
    (&["contract"], JobType::Contract),
    (&["contractor"], JobType::Contract),
    (&["freelance"], JobType::Contract),
    (&["freelancer"], JobType::Contract),
    (&["temporary"], JobType::Temporary),
    (&["seasonal"], JobType::Temporary),
    (&["fixed", "term"], JobType::Temporary),
    (&["intern"], JobType::Internship),
    (&["internship"], JobType::Internship),
    (&["co", "op"], JobType::Internship),
    (&["trainee"], JobType::Internship),
    (&["working", "student"], JobType::Internship),
    (&["volunteer"], JobType::Volunteer),
    (&["per", "diem"], JobType::PerDiem),
    (&["other"], JobType::Other),
];

const PHRASES: &[(&[&str], Workplace)] = &[
    (&["remote"], Workplace::Remote),
    (&["hybrid"], Workplace::Hybrid),
    (&["onsite"], Workplace::Onsite),
    (&["on", "site"], Workplace::Onsite),
    (&["in", "office"], Workplace::Onsite),
    (&["in", "person"], Workplace::Onsite),
];
const WORKPLACE_WORDS: &[&str] = &[
    "remote", "hybrid", "onsite", "on", "site", "in", "office", "person", "fully", "100", "only",
];
const NEGATIONS: &[&str] = &["no", "not", "non"];
const ARTICLES: &[&str] = &["a", "an", "the"];

/// Whether a text says where the work happens, as "ONSITE or REMOTE (US)" does.
pub(crate) fn names_a_workplace(text: &str) -> bool {
    !every_workplace(&words(text, &[])).is_empty()
}

fn every_workplace(text: &[String]) -> Vec<Workplace> {
    PHRASES
        .iter()
        .filter(|(phrase, _)| {
            text.windows(phrase.len())
                .enumerate()
                .any(|(start, run)| run == *phrase && !is_negated(&text[..start]))
        })
        .map(|(_, workplace)| *workplace)
        .collect()
}

pub(crate) fn is_negated(before: &[String]) -> bool {
    before
        .iter()
        .rev()
        .find(|word| !ARTICLES.contains(&word.as_str()))
        .is_some_and(|word| NEGATIONS.contains(&word.as_str()))
}

/// 1 job as a source lists it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Posting {
    /// The canonical link. A posting without 1 is keyed by its [content hash](crate::identity::content_hash).
    pub url: Option<String>,
    pub title: String,
    pub company: String,
    pub location_text: String,
    pub workplace: Workplace,
    /// Empty when the source names none that the app knows.
    pub job_types: Vec<JobType>,
    pub description: String,
    /// Milliseconds since the Unix epoch.
    pub posted_at: Option<i64>,
    /// The date in the source's own words.
    pub posted_text: String,
    pub salary_text: String,
    pub salary: Option<Salary>,
    /// The name of the source that listed it.
    pub source: &'static str,
    pub board_url: Option<String>,
}
