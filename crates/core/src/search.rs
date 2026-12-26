//! Which jobs fit what the user looks for (`coding-agent/specs/05-discovery.md`, R5.10). A scan asks it
//! before it keeps a job. A change of the search asks it again about every job a scan found.

use std::fmt;
use std::sync::atomic::AtomicU32;

use findsyoujobs_sources::filters::{Filter, Preferences, hidden_by};
use findsyoujobs_sources::posting::{Posting, Workplace as PostedWorkplace};
use findsyoujobs_sources::salary::Salary;
use findsyoujobs_store::jobs::{self, FoundJob};
use findsyoujobs_store::{Connection, StoreError, prefs as rows};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::jobs::Workplace;
use crate::places::{Index, WantedPlace};
use crate::prefs;
use crate::settings::known;

/// The part of the user's search that a job misses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SearchPart {
    Title,
    Place,
    Workplace,
    JobType,
    Pay,
    Company,
    Keyword,
    Age,
}

impl fmt::Display for SearchPart {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl From<Filter> for SearchPart {
    fn from(filter: Filter) -> Self {
        match filter {
            Filter::Title => Self::Title,
            Filter::Place => Self::Place,
            Filter::Workplace => Self::Workplace,
            Filter::JobType => Self::JobType,
            Filter::Salary => Self::Pay,
            Filter::Company => Self::Company,
            Filter::Keyword => Self::Keyword,
            Filter::Age => Self::Age,
        }
    }
}

/// What the user looked for at 1 moment, and how many new jobs a scan has kept for it.
pub(crate) struct Search {
    preferences: Preferences,
    pub places: Vec<WantedPlace>,
    index: &'static Index,
    pub now: i64,
    /// The new jobs of every board, those still being read too, so the live count is that of the list.
    pub found: AtomicU32,
}

impl Search {
    pub fn read(db: &Connection, index: &'static Index, now: i64) -> Result<Self, CoreError> {
        let prefs = prefs::read(db)?;
        Ok(Self {
            preferences: prefs.filters(),
            places: prefs.places,
            index,
            now,
            found: AtomicU32::new(0),
        })
    }

    pub fn titles(&self) -> &[String] {
        &self.preferences.titles
    }

    /// The first part of the search that the posting misses.
    pub fn misses(&self, posting: &Posting) -> Option<SearchPart> {
        let is_elsewhere = |posting: &Posting| self.index.is_elsewhere(&self.places, posting);
        hidden_by(posting, &self.preferences, is_elsewhere, self.now).map(Into::into)
    }
}

/// Keeps what the user looks for, and marks the jobs that miss it.
pub(crate) fn set(
    db: &Connection,
    index: &'static Index,
    preferences: &rows::Preferences,
) -> Result<Result<(), CoreError>, StoreError> {
    rows::set(db, preferences)?;
    Ok(check(db, index))
}

/// Marks each job a scan found with the part of the user's search that it misses now, or with none. A job
/// that only grew old misses nothing.
pub(crate) fn check(db: &Connection, index: &'static Index) -> Result<(), CoreError> {
    let mut search = Search::read(db, index, 0)?;
    search.preferences.max_age_days = None;
    for job in jobs::found(db)? {
        let (id, marked) = (job.id.clone(), job.misses.clone());
        let misses = search.misses(&posting(job)?);
        let misses = misses.map(|part| part.to_string());
        if misses != marked {
            jobs::set_misses(db, &id, misses.as_deref())?;
        }
    }
    Ok(())
}

fn posting(job: FoundJob) -> Result<Posting, CoreError> {
    Ok(Posting {
        title: job.title,
        company: job.company,
        location_text: job.location_text,
        workplace: match known("workplace", &job.workplace)? {
            Workplace::Remote => PostedWorkplace::Remote,
            Workplace::Hybrid => PostedWorkplace::Hybrid,
            Workplace::Onsite => PostedWorkplace::Onsite,
            Workplace::Unknown => PostedWorkplace::Unknown,
        },
        description: job.description,
        salary: Some(Salary {
            min: job.pay.min,
            max: job.pay.max,
            currency: job.pay.currency,
        }),
        ..Posting::default()
    })
}
