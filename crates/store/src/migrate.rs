use rusqlite::Connection;

use crate::StoreError;

/// The app's migrations in order. The database's `user_version` is the count of those applied.
pub const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_settings.sql"),
    include_str!("../migrations/0002_theme_and_language.sql"),
    include_str!("../migrations/0003_operations.sql"),
    include_str!("../migrations/0004_resume.sql"),
    include_str!("../migrations/0005_jobs.sql"),
    include_str!("../migrations/0006_applications.sql"),
    include_str!("../migrations/0007_discover.sql"),
    include_str!("../migrations/0008_llm.sql"),
    include_str!("../migrations/0009_scoring.sql"),
    include_str!("../migrations/0010_onboarding.sql"),
    include_str!("../migrations/0011_places_and_titles.sql"),
    include_str!("../migrations/0012_documents.sql"),
    include_str!("../migrations/0013_limits.sql"),
    include_str!("../migrations/0014_page_reads.sql"),
    include_str!("../migrations/0015_saved_answers.sql"),
    include_str!("../migrations/0016_applying.sql"),
    include_str!("../migrations/0017_mail.sql"),
    include_str!("../migrations/0018_registry.sql"),
    include_str!("../migrations/0019_removed_applications.sql"),
    include_str!("../migrations/0020_left_out.sql"),
    include_str!("../migrations/0021_job_text.sql"),
    include_str!("../migrations/0022_every_title_match.sql"),
    include_str!("../migrations/0023_extra_usage.sql"),
    include_str!("../migrations/0024_extra_usage_off.sql"),
    include_str!("../migrations/0025_place_unclear.sql"),
    include_str!("../migrations/0026_plain_digits.sql"),
    include_str!("../migrations/0027_text_error.sql"),
    include_str!("../migrations/0028_place_states.sql"),
    include_str!("../migrations/0029_linked_places.sql"),
    include_str!("../migrations/0030_scan_schedule.sql"),
    include_str!("../migrations/0031_onboarding_steps.sql"),
    include_str!("../migrations/0032_mail_cursors.sql"),
    include_str!("../migrations/0033_mail_providers.sql"),
    include_str!("../migrations/0034_open_boards.sql"),
    include_str!("../migrations/0035_we_work_remotely.sql"),
    include_str!("../migrations/0036_autopilot.sql"),
    include_str!("../migrations/0037_chats.sql"),
    include_str!("../migrations/0038_apply_sends.sql"),
    include_str!("../migrations/0039_run_questions.sql"),
    include_str!("../migrations/0040_refused_answers.sql"),
    include_str!("../migrations/0041_own_questions.sql"),
    include_str!("../migrations/0042_boards_off.sql"),
    include_str!("../migrations/0043_nudges.sql"),
    include_str!("../migrations/0044_people.sql"),
    include_str!("../migrations/0045_stops_before_submit.sql"),
    include_str!("../migrations/0046_run_steps.sql"),
    include_str!("../migrations/0047_settled_rows.sql"),
    include_str!("../migrations/0048_one_gate.sql"),
    include_str!("../migrations/0049_mail_reads.sql"),
    include_str!("../migrations/0050_pauses_and_drafts.sql"),
    include_str!("../migrations/0051_human_in_the_loop.sql"),
];

/// Commits each migration on its own, and waits for the disk only at the last commit, which [syncs the
/// whole log][log]. A power cut before it leaves the version of an earlier commit.
///
/// [log]: https://www.sqlite.org/pragma.html#pragma_synchronous
pub(crate) fn migrate(db: &mut Connection, from: u32, pending: &[&str]) -> Result<(), StoreError> {
    let last = pending.len();
    for (number, sql) in (1..).zip(pending) {
        let waits = if number == last { "FULL" } else { "NORMAL" };
        db.pragma_update(None, "synchronous", waits)?;
        let version = from + number as u32;
        apply(db, version, sql).map_err(|error| StoreError::MigrationFailed {
            version,
            reason: error.to_string(),
        })?;
    }
    Ok(())
}

fn apply(db: &mut Connection, version: u32, sql: &str) -> rusqlite::Result<()> {
    let transaction = db.transaction()?;
    transaction.execute_batch(sql)?;
    transaction.pragma_update(None, "user_version", version)?;
    transaction.commit()
}
