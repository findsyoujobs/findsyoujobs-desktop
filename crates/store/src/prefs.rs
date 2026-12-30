use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

use crate::StoreError;

const GET: &str = "SELECT titles, CASE WHEN places_picked THEN places END,
      workplace_remote, workplace_hybrid, workplace_onsite,
      job_types, salary_min, salary_currency, freshness_days, exclude_companies, exclude_keywords,
      scan_every
    FROM search_prefs";
const SET: &str = "UPDATE search_prefs
    SET titles = ?1, places = coalesce(?2, '[]'), places_picked = ?2 IS NOT NULL,
      workplace_remote = ?3, workplace_hybrid = ?4,
      workplace_onsite = ?5, job_types = ?6, salary_min = ?7, salary_currency = ?8,
      freshness_days = ?9, exclude_companies = ?10, exclude_keywords = ?11, scan_every = ?12";
const SUGGESTED: &str =
    "SELECT suggested_titles, suggested_from IS NOT (SELECT version FROM resume)
    FROM search_prefs WHERE suggested_from IS NOT NULL";
const SUGGEST: &str = "UPDATE search_prefs SET suggested_titles = ?1, suggested_from = ?2";
const CHECKED_BY: &str = "SELECT checked_by FROM search_prefs";
const SET_CHECKED_BY: &str = "UPDATE search_prefs SET checked_by = ?1";

pub(crate) const STATEMENTS: &[&str] = &[GET, SET, SUGGESTED, SUGGEST, CHECKED_BY, SET_CHECKED_BY];

/// What the user looks for. The core owns the shape of each JSON list and the words in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub titles: Value,
    /// `None` until the user picks the places.
    pub places: Option<Value>,
    pub remote: bool,
    pub hybrid: bool,
    pub onsite: bool,
    pub job_types: Value,
    /// The least pay a year in whole units, with its currency.
    pub floor: Option<(u32, String)>,
    pub freshness_days: Option<u16>,
    pub exclude_companies: Value,
    pub exclude_keywords: Value,
    /// How often the app scans by itself. The core owns the words.
    pub scan_every: String,
}

/// The job titles that a model suggested from the user's resume.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggested {
    pub titles: Value,
    /// Whether the user saved another resume after that.
    pub is_old: bool,
}

pub fn get(db: &Connection) -> Result<Preferences, StoreError> {
    Ok(db.query_row(GET, [], |row| {
        let amount: Option<u32> = row.get(6)?;
        let currency: Option<String> = row.get(7)?;
        Ok(Preferences {
            titles: row.get(0)?,
            places: row.get(1)?,
            remote: row.get(2)?,
            hybrid: row.get(3)?,
            onsite: row.get(4)?,
            job_types: row.get(5)?,
            floor: amount.zip(currency),
            freshness_days: row.get(8)?,
            exclude_companies: row.get(9)?,
            exclude_keywords: row.get(10)?,
            scan_every: row.get(11)?,
        })
    })?)
}

pub fn set(db: &Connection, preferences: &Preferences) -> Result<(), StoreError> {
    let (amount, currency) = preferences.floor.clone().unzip();
    db.execute(
        SET,
        (
            &preferences.titles,
            &preferences.places,
            preferences.remote,
            preferences.hybrid,
            preferences.onsite,
            &preferences.job_types,
            amount,
            currency,
            preferences.freshness_days,
            &preferences.exclude_companies,
            &preferences.exclude_keywords,
            &preferences.scan_every,
        ),
    )?;
    Ok(())
}

/// The build of the app that checked every stored job against the user's search last, or `None` before any did.
pub fn checked_by(db: &Connection) -> Result<Option<String>, StoreError> {
    Ok(db.query_row(CHECKED_BY, [], |row| row.get(0))?)
}

/// Keeps that this build of the app checked every stored job.
pub fn set_checked_by(db: &Connection, build: &str) -> Result<(), StoreError> {
    db.execute(SET_CHECKED_BY, [build])?;
    Ok(())
}

/// The suggested titles, or `None` before the first suggestion.
pub fn suggested(db: &Connection) -> Result<Option<Suggested>, StoreError> {
    let row = db.query_row(SUGGESTED, [], |row| {
        Ok(Suggested {
            titles: row.get(0)?,
            is_old: row.get(1)?,
        })
    });
    Ok(row.optional()?)
}

/// Keeps the titles that a model suggested from this version of the resume.
pub fn suggest(db: &Connection, titles: &Value, version: u32) -> Result<(), StoreError> {
    db.execute(SUGGEST, (titles, version))?;
    Ok(())
}
