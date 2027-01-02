use rusqlite::Connection;

use crate::StoreError;

const GET: &str = "SELECT operations_retention_days, log_retention_days, language, theme, country,
    scoring_cap, spend_limit_month_usd, spend_limit_day_usd, extra_usage_allowed, autopilot_apply,
    stops_before_submit, autopilot_min_score
    FROM settings";
const SET: &str = "UPDATE settings
    SET operations_retention_days = ?1, log_retention_days = ?2, language = ?3, theme = ?4,
      country = ?5, scoring_cap = ?6, spend_limit_month_usd = ?7, spend_limit_day_usd = ?8,
      extra_usage_allowed = ?9, autopilot_apply = ?10, stops_before_submit = ?11,
      autopilot_min_score = ?12";

pub(crate) const STATEMENTS: &[&str] = &[GET, SET];

/// The 1 row of settings. `None` keeps the rows or the logs for good. The core owns the words that
/// `language` and `theme` can hold. `country` is null until the user picks 1. No cap and no limit are
/// null too.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub operations_retention_days: Option<u16>,
    pub log_retention_days: Option<u16>,
    pub language: String,
    pub theme: String,
    pub country: Option<String>,
    /// How many jobs the app scores at once.
    pub scoring_cap: Option<u8>,
    pub spend_limit_month_usd: Option<f64>,
    pub spend_limit_day_usd: Option<f64>,
    /// Whether the app may pay for calls once a plan is used up.
    pub extra_usage_allowed: bool,
    /// Whether the app sends an application that the user did not press "Apply now" for.
    pub autopilot_apply: bool,
    /// Whether every run fills its form and stops before Submit.
    pub stops_before_submit: bool,
    /// The lowest score of a job that autopilot starts an application for.
    pub autopilot_min_score: u8,
}

pub fn get(db: &Connection) -> Result<Settings, StoreError> {
    Ok(db.query_row(GET, [], |row| {
        Ok(Settings {
            operations_retention_days: row.get(0)?,
            log_retention_days: row.get(1)?,
            language: row.get(2)?,
            theme: row.get(3)?,
            country: row.get(4)?,
            scoring_cap: row.get(5)?,
            spend_limit_month_usd: row.get(6)?,
            spend_limit_day_usd: row.get(7)?,
            extra_usage_allowed: row.get(8)?,
            autopilot_apply: row.get(9)?,
            stops_before_submit: row.get(10)?,
            autopilot_min_score: row.get(11)?,
        })
    })?)
}

pub fn set(db: &Connection, settings: &Settings) -> Result<(), StoreError> {
    db.execute(
        SET,
        (
            settings.operations_retention_days,
            settings.log_retention_days,
            &settings.language,
            &settings.theme,
            &settings.country,
            settings.scoring_cap,
            settings.spend_limit_month_usd,
            settings.spend_limit_day_usd,
            settings.extra_usage_allowed,
            settings.autopilot_apply,
            settings.stops_before_submit,
            settings.autopilot_min_score,
        ),
    )?;
    Ok(())
}
