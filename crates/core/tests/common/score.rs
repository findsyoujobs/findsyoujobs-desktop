//! A score that no model gave.

use findsyoujobs_store::jobs::{Score, set_score};
use findsyoujobs_store::{Connection, StoreError};
use serde_json::json;

pub fn keep_score(db: &Connection, job: &str, score: u8, now: i64) -> Result<(), StoreError> {
    let score = Score {
        score,
        reasons: json!([]),
        factors: json!([]),
        breakdown_md: String::new(),
        model: "a-model".to_owned(),
        scored_at: now,
        resume_version: 1,
        posting_version: 1,
    };
    set_score(db, job, &score)
}
