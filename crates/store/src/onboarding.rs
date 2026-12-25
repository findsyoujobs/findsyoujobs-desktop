use rusqlite::Connection;

use crate::StoreError;

const GET: &str = "SELECT step FROM onboarding";
const SET: &str = "UPDATE onboarding SET step = ?1";

pub(crate) const STATEMENTS: &[&str] = &[GET, SET];

/// The step of onboarding the user is at, or `done`. The core owns the words.
pub fn step(db: &Connection) -> Result<String, StoreError> {
    Ok(db.query_row(GET, [], |row| row.get(0))?)
}

pub fn set_step(db: &Connection, step: &str) -> Result<(), StoreError> {
    db.execute(SET, [step])?;
    Ok(())
}
