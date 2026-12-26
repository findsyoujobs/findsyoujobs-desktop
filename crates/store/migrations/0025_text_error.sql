ALTER TABLE jobs ADD COLUMN text_error TEXT;
ALTER TABLE jobs ADD COLUMN is_text_short INTEGER GENERATED ALWAYS AS (description <> '' AND NOT has_text) VIRTUAL;

DROP INDEX ix_jobs_list;
CREATE INDEX ix_jobs_list ON jobs (
  posted_at, trashed_at, closed_at, ingested_at, workplace, salary_text, search_text, id, score,
  scored_resume_version, scored_posting_version, posting_version, score_attempts, has_text, misses, is_place_unclear,
  is_text_short
);
