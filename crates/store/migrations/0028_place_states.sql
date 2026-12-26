ALTER TABLE jobs ADD COLUMN is_place_unread INTEGER GENERATED ALWAYS AS (location_text = '' AND description = '') VIRTUAL;
ALTER TABLE search_prefs ADD COLUMN checked_by TEXT;

DROP INDEX ix_jobs_list;
CREATE INDEX ix_jobs_list ON jobs (
  posted_at, trashed_at, closed_at, ingested_at, workplace, salary_text, search_text, id, score,
  scored_resume_version, scored_posting_version, posting_version, score_attempts, has_text, misses, is_place_unclear,
  is_place_unread, is_text_short
);
