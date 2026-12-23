use rusqlite::Connection;

use crate::StoreError;

const GET: &str = "SELECT operations_retention_days, log_retention_days FROM settings";
const SET: &str = "UPDATE settings SET operations_retention_days = ?1, log_retention_days = ?2";

pub(crate) const STATEMENTS: &[&str] = &[GET, SET];

/// The 1 row of settings. `None` keeps the rows or the logs for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub operations_retention_days: Option<u16>,
    pub log_retention_days: Option<u16>,
}

pub fn get(db: &Connection) -> Result<Settings, StoreError> {
    Ok(db.query_row(GET, [], |row| {
        Ok(Settings {
            operations_retention_days: row.get(0)?,
            log_retention_days: row.get(1)?,
        })
    })?)
}

pub fn set(db: &Connection, settings: Settings) -> Result<(), StoreError> {
    db.execute(
        SET,
        (
            settings.operations_retention_days,
            settings.log_retention_days,
        ),
    )?;
    Ok(())
}
